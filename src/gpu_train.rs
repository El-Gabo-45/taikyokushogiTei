#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
//! GPU training of an NNUE network with `burn`'s Wgpu backend (Vulkan/Metal/DX12).
//!
//! This is a real autodiff training loop on the graphics adapter detected by
//! [`crate::gpu`] — unlike CUDA/ROCm-only paths it works on AMD/Intel cards
//! through Vulkan. The data is TKD1 self-play; the exported file is a standard
//! TKN1 v2 network that the engine can load.

use crate::eval::nnue::Network;
use burn::module::{Module, Param, ParamId};
use burn::optim::{AdamConfig, GradientsParams, Optimizer};
use burn::prelude::*;
use burn::tensor::Distribution;
use burn::tensor::{Int, Tensor, TensorData};
use serde_json::Value;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Backend used for training: autodiff over `burn::backend::Wgpu`.
pub type TrainBackend = burn::backend::Autodiff<burn::backend::Wgpu>;

const MAGIC: &[u8] = b"TKD1";
/// v1 fixed prefix up to and including `npc`.
const REC_V1: usize = 1 + 1 + 4 + 4 + 2 + 4 + 2;
/// v2 fixed prefix: v1 + best move + capture flag + position hash + `npc`.
const REC_V2: usize = REC_V1 + 2 + 2 + 1 + 1 + 8;

/// One self-play sample with its piece list.
/// One (square, piece type, color) entry of a TKD1 sample.
type PieceEntry = (u16, u16, u8);

#[derive(Clone)]
struct Sample {
    stm: u8,
    result: i8,
    score: i32,
    pieces: Vec<PieceEntry>, // square, piece type, color
}

#[derive(Clone, Debug)]
pub struct TrainConfig {
    pub data: PathBuf,
    pub out: PathBuf,
    pub epochs: usize,
    pub batch: usize,
    pub max_samples: usize,
    pub lr: f64,
    pub lambda: f32,
    pub scale: Option<f32>,
    pub seed: u64,
    pub max_abs_score: i32,
    pub val_fraction: f32,
    pub init: Option<PathBuf>,
    pub checkpoint: Option<PathBuf>,
    pub checkpoint_best: Option<PathBuf>,
    pub log_csv: Option<PathBuf>,
    pub bucket_balance: bool,
    pub device_check: bool,
    pub verbose: bool,
}

impl TrainConfig {
    pub fn new(data: impl Into<PathBuf>, out: impl Into<PathBuf>) -> Self {
        Self {
            data: data.into(),
            out: out.into(),
            epochs: 2,
            batch: 512,
            max_samples: 0,
            lr: 2e-3,
            lambda: 0.7,
            scale: None,
            seed: 1,
            max_abs_score: 100_000,
            val_fraction: 0.05,
            init: None,
            checkpoint: None,
            checkpoint_best: None,
            log_csv: None,
            bucket_balance: false,
            device_check: false,
            verbose: false,
        }
    }
}

fn read_u16(b: &[u8], p: usize) -> u16 {
    u16::from_le_bytes([b[p], b[p + 1]])
}
fn read_u32(b: &[u8], p: usize) -> u32 {
    u32::from_le_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]])
}

type SampleList = Vec<Sample>;

fn read_samples(dir: &Path, max_abs_score: i32) -> Result<SampleList, String> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("cannot read {}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("samples_"))
        })
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("no samples_*.bin in {}", dir.display()));
    }
    let mut out = Vec::new();
    let mut dropped_score = 0usize;
    for path in files {
        let buf = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if buf.len() < 8 || &buf[..4] != MAGIC {
            return Err(format!("{}: not a TKD1 file", path.display()));
        }
        let version = read_u16(&buf, 4);
        let (rec_size, n_offset) = match version {
            1 => (REC_V1, 16),
            2 => (REC_V2, 30),
            other => {
                return Err(format!(
                    "{}: unsupported TKD1 version {other}",
                    path.display()
                ));
            }
        };
        let mut p = 8;
        while p + rec_size <= buf.len() {
            let stm = buf[p];
            let result = buf[p + 1] as i8;
            let score = read_u32(&buf, p + 2) as i32;
            let n = read_u16(&buf, p + n_offset) as usize;
            p += rec_size;
            if p + 4 * n > buf.len() {
                return Err(format!("{}: truncated record", path.display()));
            }
            let mut pieces = Vec::with_capacity(n);
            for i in 0..n {
                let packed = read_u16(&buf, p + 4 * i + 2);
                pieces.push((
                    read_u16(&buf, p + 4 * i),
                    packed & 0x1FF,
                    (packed >> 9) as u8,
                ));
            }
            p += 4 * n;
            if score.abs() > max_abs_score {
                dropped_score += 1;
                continue;
            }
            out.push(Sample {
                stm,
                result,
                score,
                pieces,
            });
        }
    }
    if dropped_score > 0 {
        println!("filtered {dropped_score} samples with |score| > {max_abs_score}");
    }
    Ok(out)
}

#[derive(Clone)]
struct ArchInfo {
    classes: usize,
    class_map: Vec<u8>,
    thresholds: Vec<u16>,
    eval_limit: i32,
}

fn read_arch() -> Result<ArchInfo, String> {
    let v: Value = serde_json::from_str(include_str!("../rules/nnue_arch.json"))
        .map_err(|e| format!("nnue_arch.json: {e}"))?;
    let classes = v["num_classes"].as_u64().unwrap_or(27) as usize;
    let class_map = v["class_map"]
        .as_array()
        .ok_or("class_map missing")?
        .iter()
        .map(|x| x.as_u64().unwrap_or(0) as u8)
        .collect();
    let thresholds = v["thresholds_pieces"]
        .as_array()
        .ok_or("thresholds_pieces missing")?
        .iter()
        .map(|x| x.as_u64().unwrap_or(0) as u16)
        .collect();
    Ok(ArchInfo {
        classes,
        class_map,
        thresholds,
        eval_limit: v["eval_limit"].as_i64().unwrap_or(250_000) as i32,
    })
}

fn bucket_of(npieces: usize, thresholds: &[u16]) -> usize {
    thresholds
        .iter()
        .filter(|&&t| (npieces as u16) >= t)
        .count()
}

fn auto_scale(scores: &[i32]) -> f32 {
    let mut v: Vec<f32> = scores.iter().map(|&s| (s as f32).abs()).collect();
    if v.is_empty() {
        return 20_000.0;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let mid = v.len() / 2;
    let median = if v.len() % 2 == 0 {
        f32::midpoint(v[mid - 1], v[mid])
    } else {
        v[mid]
    };
    (median / 0.693_147_2).clamp(500.0, 100_000.0)
}

#[derive(Clone, Copy)]
struct Lcg(u64);
impl Lcg {
    fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.0 >> 32) as u32
    }
    fn next_f32(&mut self) -> f32 {
        (self.next_u32() as f32) / (u32::MAX as f32)
    }
}

fn shuffle<T>(items: &mut [T], rng: &mut Lcg) {
    let mut i = items.len();
    while i > 1 {
        i -= 1;
        let j = (rng.next_u32() as usize) % (i + 1);
        items.swap(i, j);
    }
}

fn sample_indices(indices: &[usize], weights: &[f32], n: usize, rng: &mut Lcg) -> Vec<usize> {
    if indices.is_empty() || n == 0 {
        return Vec::new();
    }
    let total: f32 = weights.iter().sum();
    if !total.is_finite() || total <= 0.0 {
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(indices[(rng.next_u32() as usize) % indices.len()]);
        }
        return out;
    }
    let mut cum = Vec::with_capacity(weights.len());
    let mut acc = 0.0f32;
    for &w in weights {
        acc += w;
        cum.push(acc);
    }
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let r = rng.next_f32() * total;
        let mut lo = 0usize;
        let mut hi = cum.len();
        while lo < hi {
            let mid = (lo + hi) / 2;
            if r <= cum[mid] {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        let idx = lo.min(indices.len() - 1);
        out.push(indices[idx]);
    }
    out
}

fn bucket_balanced_indices(
    samples: &[Sample],
    indices: &[usize],
    arch: &ArchInfo,
    n: usize,
    rng: &mut Lcg,
) -> Vec<usize> {
    let mut counts = vec![0usize; arch.thresholds.len() + 1];
    for &i in indices {
        counts[bucket_of(samples[i].pieces.len(), &arch.thresholds)] += 1;
    }
    let mut weights = Vec::with_capacity(indices.len());
    for &i in indices {
        let b = bucket_of(samples[i].pieces.len(), &arch.thresholds);
        let c = counts[b].max(1);
        weights.push(1.0 / c as f32);
    }
    sample_indices(indices, &weights, n, rng)
}

struct Batch {
    x0: Vec<f32>,
    x1: Vec<f32>,
    stm: Vec<i64>,
    bucket: Vec<i64>,
    target: Vec<f32>,
}

fn make_batch(samples: &[Sample], ids: &[usize], arch: &ArchInfo, lam: f32, sc: f32) -> Batch {
    let dims = arch.classes * 2 * 1296;
    let b = ids.len();
    let (mut x0, mut x1) = (vec![0.0; dims * b], vec![0.0; dims * b]);
    let (mut stm, mut bucket, mut target) = (
        Vec::with_capacity(b),
        Vec::with_capacity(b),
        Vec::with_capacity(b),
    );
    for (i, &sid) in ids.iter().enumerate() {
        let s = &samples[sid];
        for &(sq, pt, color) in &s.pieces {
            let class = arch.class_map.get(pt as usize).copied().unwrap_or(0) as usize;
            for (p, dst) in [(0usize, &mut x0), (1usize, &mut x1)] {
                let rot = if p == 1 {
                    1295usize.saturating_sub(sq as usize)
                } else {
                    sq as usize
                };
                let plane = if usize::from(color) == p {
                    class
                } else {
                    arch.classes + class
                };
                let idx = plane * 1296 + rot;
                if idx < dims {
                    dst[i * dims + idx] = 1.0;
                }
            }
        }
        stm.push(i64::from(s.stm));
        bucket.push(bucket_of(s.pieces.len(), &arch.thresholds) as i64);
        let sig = 1.0 / (1.0 + (-(s.score as f32) / sc).exp());
        let res = f32::midpoint(f32::from(s.result), 1.0);
        target.push(lam * sig + (1.0 - lam) * res);
    }
    Batch {
        x0,
        x1,
        stm,
        bucket,
        target,
    }
}

#[derive(Module, Debug)]
struct NnueModel<B: Backend> {
    ft: Param<Tensor<B, 2>>,
    ft_bias: Param<Tensor<B, 1>>,
    psqt: Param<Tensor<B, 2>>,
    fc0_w: Param<Tensor<B, 3>>,
    fc0_b: Param<Tensor<B, 2>>,
    fc1_w: Param<Tensor<B, 3>>,
    fc1_b: Param<Tensor<B, 2>>,
    fc2_w: Param<Tensor<B, 2>>,
    fc2_b: Param<Tensor<B, 1>>,
}

impl<B: Backend> NnueModel<B> {
    fn init(device: &B::Device, dims: usize) -> Self {
        let normal = Distribution::Normal(0.0, 0.05);
        let t = |shape: [usize; 2], d| {
            Param::initialized(ParamId::new(), Tensor::<B, 2>::random(shape, d, device))
        };
        let t3 = |shape: [usize; 3], d| {
            Param::initialized(ParamId::new(), Tensor::<B, 3>::random(shape, d, device))
        };
        Self {
            ft: t([dims, 256], normal),
            ft_bias: Param::initialized(ParamId::new(), Tensor::<B, 1>::full([256], 8.0, device)),
            psqt: Param::initialized(ParamId::new(), Tensor::<B, 2>::zeros([dims, 8], device)),
            fc0_w: t3([8, 256, 16], normal),
            fc0_b: Param::initialized(ParamId::new(), Tensor::<B, 2>::zeros([8, 16], device)),
            fc1_w: t3([8, 16, 32], normal),
            fc1_b: Param::initialized(ParamId::new(), Tensor::<B, 2>::zeros([8, 32], device)),
            fc2_w: t([8, 32], normal),
            fc2_b: Param::initialized(ParamId::new(), Tensor::<B, 1>::zeros([8], device)),
        }
    }

    fn forward(
        &self,
        x0: Tensor<B, 2>,
        x1: Tensor<B, 2>,
        stm: Tensor<B, 1, Int>,
        bucket: Tensor<B, 1, Int>,
    ) -> Tensor<B, 1> {
        let bias = self.ft_bias.val().unsqueeze();
        let a0 = (x0.clone().matmul(self.ft.val()) + bias.clone()).clamp(0.0, 127.0);
        let a1 = (x1.clone().matmul(self.ft.val()) + bias).clamp(0.0, 127.0);
        let b0dim = x0.dims()[0];
        let black = stm
            .clone()
            .equal_elem(0)
            .reshape([b0dim, 1])
            .expand::<2, _>([b0dim, 256]);
        let us = a0.clone().mask_where(black.clone(), a1.clone());
        let them = a1.mask_where(black, a0);
        let pw = us.mul(them).div_scalar(128.0);
        let b = b0dim;

        let w0 = self.fc0_w.val().select(0, bucket.clone());
        let b0 = self.fc0_b.val().select(0, bucket.clone());
        let h0 = pw
            .reshape([b, 1, 256])
            .matmul(w0)
            .squeeze::<2>()
            .add(b0)
            .clamp(0.0, 127.0);
        let w1 = self.fc1_w.val().select(0, bucket.clone());
        let b1 = self.fc1_b.val().select(0, bucket.clone());
        let h1 = h0
            .reshape([b, 1, 16])
            .matmul(w1)
            .squeeze::<2>()
            .add(b1)
            .clamp(0.0, 127.0);
        let w2 = self.fc2_w.val().select(0, bucket.clone());
        let b2 = self.fc2_b.val().select(0, bucket.clone());
        let dense = h1.mul(w2).sum_dims_squeeze::<1, _>(&[1]).add(b2);

        let p0 = x0
            .clone()
            .matmul(self.psqt.val())
            .gather(1, bucket.clone().reshape([b, 1]))
            .squeeze::<1>();
        let p1 = x1
            .matmul(self.psqt.val())
            .gather(1, bucket.reshape([b, 1]))
            .squeeze::<1>();
        let stm_black = stm.equal_elem(0);
        let psqt = p0
            .clone()
            .sub(p1.clone())
            .mask_where(stm_black, p1.sub(p0))
            .div_scalar(2.0);
        psqt.add(dense)
    }
}

type Dev = <TrainBackend as burn::tensor::backend::BackendTypes>::Device;

fn param1(data: Vec<f32>, shape: [usize; 1], device: &Dev) -> Param<Tensor<TrainBackend, 1>> {
    Param::initialized(
        ParamId::new(),
        Tensor::<TrainBackend, 1>::from_data(TensorData::new(data, shape), device),
    )
}

fn param2(data: Vec<f32>, shape: [usize; 2], device: &Dev) -> Param<Tensor<TrainBackend, 2>> {
    Param::initialized(
        ParamId::new(),
        Tensor::<TrainBackend, 2>::from_data(TensorData::new(data, shape), device),
    )
}

fn param3(data: Vec<f32>, shape: [usize; 3], device: &Dev) -> Param<Tensor<TrainBackend, 3>> {
    Param::initialized(
        ParamId::new(),
        Tensor::<TrainBackend, 3>::from_data(TensorData::new(data, shape), device),
    )
}

fn deq_i16(v: &[i16], scale: f32) -> Vec<f32> {
    v.iter().map(|&x| f32::from(x) / scale).collect()
}
fn deq_i32(v: &[i32], scale: f32) -> Vec<f32> {
    v.iter()
        .map(|&x| (x as f64 / f64::from(scale)) as f32)
        .collect()
}
fn deq_i8(v: &[i8], scale: f32) -> Vec<f32> {
    v.iter().map(|&x| f32::from(x) / scale).collect()
}

fn warm_start(
    mut model: NnueModel<TrainBackend>,
    net: &Network,
    dims: usize,
    device: &Dev,
) -> Result<NnueModel<TrainBackend>, String> {
    let check = |name: &str, got: usize, want: usize| {
        if got == want {
            Ok(())
        } else {
            Err(format!(
                "--init network has {got} {name} values, expected {want} (different architecture?)"
            ))
        }
    };
    check("ft", net.ft.len(), dims * 256)?;
    check("ft_bias", net.ft_bias.len(), 256)?;
    check("psqt", net.psqt.len(), dims * 8)?;
    check("fc0_w", net.fc0_w.len(), 8 * 256 * 16)?;
    check("fc0_b", net.fc0_b.len(), 8 * 16)?;
    check("fc1_w", net.fc1_w.len(), 8 * 16 * 32)?;
    check("fc1_b", net.fc1_b.len(), 8 * 32)?;
    check("fc2_w", net.fc2_w.len(), 8 * 32)?;
    check("fc2_b", net.fc2_b.len(), 8)?;

    model.ft = param2(deq_i16(&net.ft, 64.0), [dims, 256], device);
    model.ft_bias = param1(deq_i32(&net.ft_bias, 64.0), [256], device);
    model.psqt = param2(deq_i32(&net.psqt, 16.0), [dims, 8], device);
    model.fc0_w = param3(deq_i8(&net.fc0_w, 64.0), [8, 256, 16], device);
    model.fc0_b = param2(deq_i32(&net.fc0_b, 64.0), [8, 16], device);
    model.fc1_w = param3(deq_i8(&net.fc1_w, 64.0), [8, 16, 32], device);
    model.fc1_b = param2(deq_i32(&net.fc1_b, 64.0), [8, 32], device);
    model.fc2_w = param2(deq_i8(&net.fc2_w, 16.0), [8, 32], device);
    model.fc2_b = param1(deq_i32(&net.fc2_b, 16.0), [8], device);
    Ok(model)
}

fn tensor_batch(
    batch: Batch,
    dims: usize,
    device: &Dev,
) -> (
    Tensor<TrainBackend, 2>,
    Tensor<TrainBackend, 2>,
    Tensor<TrainBackend, 1, Int>,
    Tensor<TrainBackend, 1, Int>,
    Tensor<TrainBackend, 1>,
    usize,
) {
    let b = batch.target.len();
    let x0 = Tensor::<TrainBackend, 2>::from_data(TensorData::new(batch.x0, [b, dims]), device);
    let x1 = Tensor::<TrainBackend, 2>::from_data(TensorData::new(batch.x1, [b, dims]), device);
    let stm = Tensor::<TrainBackend, 1, Int>::from_data(TensorData::new(batch.stm, [b]), device);
    let bucket =
        Tensor::<TrainBackend, 1, Int>::from_data(TensorData::new(batch.bucket, [b]), device);
    let target = Tensor::<TrainBackend, 1>::from_data(TensorData::new(batch.target, [b]), device);
    (x0, x1, stm, bucket, target, b)
}

fn loss_value(loss: &Tensor<TrainBackend, 1>) -> f64 {
    let ld = loss.clone().into_data().convert::<f64>();
    ld.as_slice().unwrap_or(&[]).first().copied().unwrap_or(0.0)
}

fn forward_loss(
    model: &NnueModel<TrainBackend>,
    samples: &[Sample],
    ids: &[usize],
    arch: &ArchInfo,
    cfg: &TrainConfig,
    sc: f32,
    dims: usize,
    device: &Dev,
) -> Tensor<TrainBackend, 1> {
    let batch = make_batch(samples, ids, arch, cfg.lambda, sc);
    let (x0, x1, stm, bucket, target, _b) = tensor_batch(batch, dims, device);
    let pred = model.forward(x0, x1, stm, bucket);
    pred.sub(target).powf_scalar(2.0).mean()
}

fn eval_mse(
    model: &NnueModel<TrainBackend>,
    samples: &[Sample],
    ids: &[usize],
    arch: &ArchInfo,
    cfg: &TrainConfig,
    sc: f32,
    dims: usize,
    device: &Dev,
) -> f64 {
    if ids.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0f64;
    let mut n = 0usize;
    for chunk in ids.chunks(cfg.batch.max(1)) {
        let loss = forward_loss(model, samples, chunk, arch, cfg, sc, dims, device);
        sum += loss_value(&loss);
        n += 1;
    }
    sum / n.max(1) as f64
}

fn append_csv(path: &Path, epoch: usize, train_mse: f64, val_mse: f64) -> Result<(), String> {
    let exists = path.exists();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    if !exists {
        writeln!(f, "epoch,train_mse,val_mse").map_err(|e| e.to_string())?;
    }
    writeln!(f, "{epoch},{train_mse:.8},{val_mse:.8}").map_err(|e| e.to_string())
}

fn save_checkpoint(
    path: &Path,
    model: &NnueModel<TrainBackend>,
    arch: &ArchInfo,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    let net = quantize(model, arch);
    net.save(path)
        .map_err(|e| format!("cannot save {}: {e}", path.display()))
}

fn device_check(
    model: &NnueModel<TrainBackend>,
    samples: &[Sample],
    ids: &[usize],
    arch: &ArchInfo,
    cfg: &TrainConfig,
    sc: f32,
    dims: usize,
    device: &Dev,
) -> Result<(), String> {
    let take = ids.len().min(cfg.batch.max(32));
    if take < 2 {
        return Err("need >= 2 samples for --device-check".to_owned());
    }
    let batch_ids: Vec<usize> = ids[..take].to_vec();
    let loss = forward_loss(model, samples, &batch_ids, arch, cfg, sc, dims, device);
    let v = loss_value(&loss);
    if !v.is_finite() {
        return Err(format!("device-check forward loss is not finite: {v}"));
    }
    let grads = loss.backward();
    let _params = GradientsParams::from_grads(grads, model);
    println!("device-check OK: forward+backward finite (loss={v:.6}, batch={take})");
    Ok(())
}

fn make_train_order(
    samples: &[Sample],
    train_ids: &[usize],
    arch: &ArchInfo,
    cfg: &TrainConfig,
    rng: &mut Lcg,
) -> Vec<usize> {
    if cfg.bucket_balance {
        let n = train_ids.len();
        bucket_balanced_indices(samples, train_ids, arch, n, rng)
    } else {
        let mut order = train_ids.to_vec();
        shuffle(&mut order, rng);
        order
    }
}

/// Train a network on TKD1 data using the GPU, then save raw TKN1.
///
/// # Errors
///
/// Returns a message for unreadable data, bad architecture or a failed save.
pub fn run(cfg: &TrainConfig) -> Result<(), String> {
    let arch = read_arch()?;
    let mut samples = read_samples(&cfg.data, cfg.max_abs_score)?;
    if samples.len() < 32 {
        return Err(format!("only {} samples; need >= 32", samples.len()));
    }
    let dims = arch.classes * 2 * 1296;
    let mut rng = Lcg(cfg.seed);

    // Optional deterministic downsample.
    shuffle(&mut samples, &mut rng);
    if cfg.max_samples > 0 && samples.len() > cfg.max_samples.max(32) {
        samples.truncate(cfg.max_samples.max(32));
    }

    let sc = cfg.scale.unwrap_or_else(|| {
        let scores: Vec<i32> = samples.iter().map(|s| s.score).collect();
        auto_scale(&scores)
    });

    // Deterministic train/val split.
    let mut ids: Vec<usize> = (0..samples.len()).collect();
    shuffle(&mut ids, &mut rng);
    let mut val_n = ((ids.len() as f32) * cfg.val_fraction.clamp(0.0, 0.5)).round() as usize;
    if ids.len() >= 64 && val_n == 0 && cfg.val_fraction > 0.0 {
        val_n = 1;
    }
    if val_n >= ids.len() {
        val_n = ids.len() / 10;
    }
    let val_ids = ids[..val_n].to_vec();
    let train_ids = ids[val_n..].to_vec();
    if train_ids.is_empty() {
        return Err("no training samples after validation split".to_owned());
    }

    println!(
        "training on {} samples (train={}, val={}, batch={}, buckets={}, scale={sc:.1}, lambda={})",
        samples.len(),
        train_ids.len(),
        val_ids.len(),
        cfg.batch,
        arch.thresholds.len() + 1,
        cfg.lambda
    );

    let device = <TrainBackend as burn::tensor::backend::BackendTypes>::Device::default();
    let mut model: NnueModel<TrainBackend> = NnueModel::init(&device, dims);
    if let Some(path) = &cfg.init {
        let net =
            Network::load(path).map_err(|e| format!("cannot load {}: {e}", path.display()))?;
        model = warm_start(model, &net, dims, &device)?;
        println!("warm start: initialized weights from {}", path.display());
    }

    if cfg.device_check {
        device_check(&model, &samples, &train_ids, &arch, cfg, sc, dims, &device)?;
    }

    let mut optim = AdamConfig::new().init::<TrainBackend, NnueModel<TrainBackend>>();
    let mut prev_epoch_mse: Option<f64> = None;
    let mut best_val = f64::INFINITY;

    for epoch in 0..cfg.epochs {
        let order = make_train_order(&samples, &train_ids, &arch, cfg, &mut rng);
        let mut loss_sum = 0.0f64;
        let mut batch_count = 0usize;
        let mut non_finite = 0usize;
        for (step, chunk) in order.chunks(cfg.batch.max(1)).enumerate() {
            let loss = forward_loss(&model, &samples, chunk, &arch, cfg, sc, dims, &device);
            let batch_loss = loss_value(&loss);
            if !batch_loss.is_finite() {
                non_finite += 1;
            }
            loss_sum += batch_loss;
            if cfg.verbose {
                println!(
                    "  epoch {}/{ } batch {step}: loss {batch_loss:.6}",
                    epoch + 1,
                    cfg.epochs
                );
            }
            let grads = loss.backward();
            let params = GradientsParams::from_grads(grads, &model);
            model = optim.step(cfg.lr, model, params);
            batch_count += 1;
        }

        let train_mse = loss_sum / batch_count.max(1) as f64;
        let val_mse = eval_mse(&model, &samples, &val_ids, &arch, cfg, sc, dims, &device);
        println!(
            "epoch {}/{}: train_mse={train_mse:.6} val_mse={val_mse:.6}",
            epoch + 1,
            cfg.epochs
        );

        if let Some(csv) = &cfg.log_csv {
            append_csv(csv, epoch + 1, train_mse, val_mse)?;
        }
        if let Some(path) = &cfg.checkpoint {
            save_checkpoint(path, &model, &arch)?;
        }
        if val_mse.is_finite() && val_mse < best_val {
            best_val = val_mse;
            if let Some(path) = &cfg.checkpoint_best {
                save_checkpoint(path, &model, &arch)?;
            }
        }

        if non_finite > 0 {
            eprintln!(
                "warning: {non_finite}/{batch_count} batches produced non-finite loss; training is unstable (try a lower lr)"
            );
        }
        if let Some(prev) = prev_epoch_mse {
            if (train_mse - prev).abs() < f64::EPSILON {
                eprintln!(
                    "warning: epoch loss did not change ({train_mse:.6}); training may have stalled (try --debug, a different lr, or --init)"
                );
            }
        }
        prev_epoch_mse = Some(train_mse);
    }

    let net = quantize(&model, &arch);
    net.save(&cfg.out)
        .map_err(|e| format!("cannot save {}: {e}", cfg.out.display()))?;
    println!("wrote {} (TKN1 v2, trained on GPU)", cfg.out.display());
    Ok(())
}

fn to_vec<B: Backend, const D: usize>(t: Tensor<B, D>) -> Vec<f32> {
    t.into_data()
        .convert::<f32>()
        .as_slice()
        .unwrap_or(&[])
        .to_vec()
}

fn qi16(v: f32, scale: f32) -> i16 {
    (v * scale).round().clamp(-32767.0, 32767.0) as i16
}
fn qi32(v: f32, scale: f32) -> i32 {
    let max = i32::MAX as f64;
    (f64::from(v) * f64::from(scale)).round().clamp(-max, max) as i32
}
fn qi8(v: f32, scale: f32) -> i8 {
    (v * scale).round().clamp(-127.0, 127.0) as i8
}

fn quantize(model: &NnueModel<TrainBackend>, arch: &ArchInfo) -> Network {
    let ft = to_vec(model.ft.val())
        .iter()
        .map(|&v| qi16(v, 64.0))
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let ft_bias = to_vec(model.ft_bias.val())
        .iter()
        .map(|&v| qi32(v, 64.0))
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let psqt = to_vec(model.psqt.val())
        .iter()
        .map(|&v| qi32(v, 16.0))
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let fc0_w = to_vec(model.fc0_w.val())
        .iter()
        .map(|&v| qi8(v, 64.0))
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let fc0_b = to_vec(model.fc0_b.val())
        .iter()
        .map(|&v| qi32(v, 64.0))
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let fc1_w = to_vec(model.fc1_w.val())
        .iter()
        .map(|&v| qi8(v, 64.0))
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let fc1_b = to_vec(model.fc1_b.val())
        .iter()
        .map(|&v| qi32(v, 64.0))
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let fc2_w = to_vec(model.fc2_w.val())
        .iter()
        .map(|&v| qi8(v, 16.0))
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let fc2_b = to_vec(model.fc2_b.val())
        .iter()
        .map(|&v| qi32(v, 16.0))
        .collect::<Vec<_>>()
        .into_boxed_slice();

    let spec = crate::eval::nnue::arch::ArchSpec::embedded();
    let mut thresholds = [0u16; crate::eval::nnue::arch::NUM_THRESHOLDS];
    thresholds.copy_from_slice(&spec.thresholds_pieces);
    Network {
        planes: spec.planes(),
        class_map: spec.class_map.clone(),
        thresholds,
        arch_hash: spec.arch_hash(),
        eval_limit: arch.eval_limit,
        tt_salt: rand::random(),
        ft,
        ft_bias,
        psqt,
        fc0_w,
        fc0_b,
        fc1_w,
        fc1_b,
        fc2_w,
        fc2_b,
    }
}
