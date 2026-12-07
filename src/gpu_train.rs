#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
//! GPU training of an NNUE network with `burn`'s Wgpu backend (Vulkan/Metal/DX12).
//!
//! This is a real autodiff training loop on the graphics adapter detected by
//! [`crate::gpu`] — unlike CUDA/ROCm-only paths it works on AMD/Intel cards
//! through Vulkan. The data is TKD1 self-play; the exported file is a standard
//! TKN1 v2 network that the engine can load.

use crate::eval::nnue::Network;
use burn::module::{Module, Param};
use burn::optim::{AdamConfig, GradientsParams, Optimizer};
use burn::prelude::*;
use burn::tensor::Distribution;
use burn::tensor::{Int, Tensor, TensorData};
use serde_json::Value;
use std::path::Path;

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

struct Sample {
    stm: u8,
    result: i8,
    score: i32,
    pieces: Vec<PieceEntry>, // square, piece type, color
}

fn read_u16(b: &[u8], p: usize) -> u16 {
    u16::from_le_bytes([b[p], b[p + 1]])
}
fn read_u32(b: &[u8], p: usize) -> u32 {
    u32::from_le_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]])
}

/// Errors on a missing/unreadable directory or a malformed TKD1 file.
type SampleList = Vec<Sample>;

fn read_samples(dir: &Path) -> Result<SampleList, String> {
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
            out.push(Sample {
                stm,
                result,
                score,
                pieces,
            });
        }
    }
    Ok(out)
}

/// Architecture constants from the single source of truth.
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

/// Dense feature vectors for both perspectives, plus metadata.
struct Batch {
    x0: Vec<f32>,
    x1: Vec<f32>,
    stm: Vec<i64>,
    bucket: Vec<i64>,
    target: Vec<f32>,
}

/// Dense features for one batch.
///
/// Batches are built one at a time: a single 512-sample batch already occupies
/// ~286 MB at 69,984 dimensions, so precomputing every batch of a real dataset
/// would need hundreds of gigabytes. Building on demand keeps memory constant
/// and lets `gpu-train` use the whole corpus instead of a small cap.
fn make_batch(samples: &[Sample], arch: &ArchInfo, lam: f32, sc: f32) -> Batch {
    let dims = arch.classes * 2 * 1296;
    let b = samples.len();
    let (mut x0, mut x1) = (vec![0.0; dims * b], vec![0.0; dims * b]);
    let (mut stm, mut bucket, mut target) = (
        Vec::with_capacity(b),
        Vec::with_capacity(b),
        Vec::with_capacity(b),
    );
    for (i, s) in samples.iter().enumerate() {
        for &(sq, pt, color) in &s.pieces {
            let class = arch.class_map.get(pt as usize).copied().unwrap_or(0) as usize;
            for (p, dst) in [(0usize, &mut x0), (1usize, &mut x1)] {
                let rot = if p == 1 {
                    1295usize.saturating_sub(sq as usize)
                } else {
                    sq as usize
                };
                let plane = if color as usize == p {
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
        stm.push(s.stm as i64);
        bucket.push(bucket_of(s.pieces.len(), &arch.thresholds) as i64);
        let sig = 1.0 / (1.0 + (-s.score as f32 / sc).exp());
        let res = f32::midpoint(s.result as f32, 1.0);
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

/// NNUE model in burn, architecture-compatible with TKN1 v2.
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
    fn init(device: &B::Device, dims: usize, _classes: usize) -> Self {
        let normal = Distribution::Normal(0.0, 0.05);
        // `Param::from_tensor` marks the tensor require_grad. `Param::initialized`
        // does not: with an autodiff backend that silently produces zero gradients,
        // so the optimizer never changes any weight.
        let t = |shape: [usize; 2], d| Param::from_tensor(Tensor::<B, 2>::random(shape, d, device));
        let t3 =
            |shape: [usize; 3], d| Param::from_tensor(Tensor::<B, 3>::random(shape, d, device));
        Self {
            ft: t([dims, 256], normal),
            ft_bias: Param::from_tensor(Tensor::<B, 1>::full([256], 8.0, device)),
            psqt: Param::from_tensor(Tensor::<B, 2>::zeros([dims, 8], device)),
            fc0_w: t3([8, 256, 16], normal),
            fc0_b: Param::from_tensor(Tensor::<B, 2>::zeros([8, 16], device)),
            fc1_w: t3([8, 16, 32], normal),
            fc1_b: Param::from_tensor(Tensor::<B, 2>::zeros([8, 32], device)),
            fc2_w: t([8, 32], normal),
            fc2_b: Param::from_tensor(Tensor::<B, 1>::zeros([8], device)),
        }
    }

    #[allow(clippy::needless_pass_by_value)]
    // Tensors are consumed by matmul/broadcast ops below; keeping them owned
    // avoids an extra clone on every forward pass of the training loop.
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
            .clone()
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

/// Device of the Wgpu autodiff backend.
type Dev = <TrainBackend as burn::tensor::backend::BackendTypes>::Device;

// Warm-started params must be require_grad too, or the optimizer receives no
// gradients (see `NnueModel::init`).
fn param1(data: Vec<f32>, shape: [usize; 1], device: &Dev) -> Param<Tensor<TrainBackend, 1>> {
    Param::from_tensor(Tensor::<TrainBackend, 1>::from_data(
        TensorData::new(data, shape),
        device,
    ))
}

fn param2(data: Vec<f32>, shape: [usize; 2], device: &Dev) -> Param<Tensor<TrainBackend, 2>> {
    Param::from_tensor(Tensor::<TrainBackend, 2>::from_data(
        TensorData::new(data, shape),
        device,
    ))
}

fn param3(data: Vec<f32>, shape: [usize; 3], device: &Dev) -> Param<Tensor<TrainBackend, 3>> {
    Param::from_tensor(Tensor::<TrainBackend, 3>::from_data(
        TensorData::new(data, shape),
        device,
    ))
}

fn deq_i16(v: &[i16], scale: f32) -> Vec<f32> {
    v.iter().map(|&x| f32::from(x) / scale).collect()
}
fn deq_i32(v: &[i32], scale: f32) -> Vec<f32> {
    #[allow(clippy::cast_precision_loss)]
    v.iter().map(|&x| x as f32 / scale).collect()
}
fn deq_i8(v: &[i8], scale: f32) -> Vec<f32> {
    v.iter().map(|&x| f32::from(x) / scale).collect()
}

/// Initialise the float model from an existing TKN1 network (warm start).
///
/// The integer weights are divided by the same fixed-point scales that
/// [`quantize`] applies, so the exported file round-trips almost exactly.
#[allow(clippy::type_complexity)]
// The return type nests the generic model type with the autodiff backend; it
// is stable across this module and does not deserve an alias.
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

/// Train a network on TKD1 data using the GPU, then save raw TKN1.
///
/// `init` warm-starts from a TKN1 network (dequantised to float) instead of
/// random weights; it must use the same architecture hash. `verbose` prints
/// the loss of every batch so training runs can be debugged without touching
/// the code.
///
/// # Panics
///
/// Panics when the searcher device has no default or tensor data cannot be read.
/// # Errors
///
/// Returns a message for unreadable data, bad architecture or a failed save.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cognitive_complexity
)]
// One argument over the default: the six training knobs are passed verbatim
// from the CLI and bundling them in a struct would add indirection.
#[allow(clippy::type_complexity)]
// The return type nests the generic model type with the autodiff backend; it
// is stable across this module and does not deserve an alias.
pub fn run(
    data: &Path,
    out: &Path,
    epochs: usize,
    batch_size: usize,
    max_samples: usize,
    lr: f32,
    init: Option<&Path>,
    verbose: bool,
) -> Result<(), String> {
    let arch = read_arch()?;
    let samples = read_samples(data)?;
    if samples.len() < 32 {
        return Err(format!("only {} samples; need >= 32", samples.len()));
    }
    let dims = arch.classes * 2 * 1296;
    let sc = 20_000.0f32;
    // `max_samples == 0` uses the whole dataset. Batches are built on demand
    // (see `make_batch`), so the full corpus fits in memory even though one
    // 512-sample batch of dense features is ~286 MB.
    let used = if max_samples == 0 {
        samples.len()
    } else {
        samples.len().min(max_samples.max(32))
    };
    let samples = &samples[..used];
    println!(
        "training on {} samples ({} batches/epoch, batch={})",
        samples.len(),
        samples.len().div_ceil(batch_size),
        batch_size
    );
    let device = <TrainBackend as burn::tensor::backend::BackendTypes>::Device::default();
    let mut model: NnueModel<TrainBackend> = NnueModel::init(&device, dims, arch.classes);
    if let Some(path) = init {
        let net =
            Network::load(path).map_err(|e| format!("cannot load {}: {e}", path.display()))?;
        model = warm_start(model, &net, dims, &device)?;
        println!("warm start: initialized weights from {}", path.display());
    }
    let mut optim = AdamConfig::new().init::<TrainBackend, NnueModel<TrainBackend>>();
    let mut prev_epoch_mse: Option<f64> = None;
    let mut checked_grads = false;

    for epoch in 0..epochs {
        let mut loss_sum = 0.0;
        let mut batch_count = 0usize;
        let mut non_finite = 0usize;
        for chunk in samples.chunks(batch_size) {
            let batch = make_batch(chunk, &arch, 0.7, sc);
            let b = batch.x0.len() / dims;
            let x0 =
                Tensor::<TrainBackend, 2>::from_data(TensorData::new(batch.x0, [b, dims]), &device);
            let x1 =
                Tensor::<TrainBackend, 2>::from_data(TensorData::new(batch.x1, [b, dims]), &device);
            let stm =
                Tensor::<TrainBackend, 1, Int>::from_data(TensorData::new(batch.stm, [b]), &device);
            let bucket = Tensor::<TrainBackend, 1, Int>::from_data(
                TensorData::new(batch.bucket, [b]),
                &device,
            );
            let target =
                Tensor::<TrainBackend, 1>::from_data(TensorData::new(batch.target, [b]), &device);
            let pred = model.forward(x0, x1, stm, bucket);
            let loss = pred.clone().sub(target).powf_scalar(2.0).sum();
            let ld = loss.clone().into_data().convert::<f64>();
            let batch_loss: f64 = ld.as_slice().unwrap_or(&[]).first().copied().unwrap_or(0.0);
            if !batch_loss.is_finite() {
                non_finite += 1;
            }
            loss_sum += batch_loss;
            let grads = loss.backward();
            let params = GradientsParams::from_grads(grads, &model);
            // Silent no-op training is worse than a clear failure: with
            // `Param::initialized` (no require_grad) the optimizer used to get
            // an empty gradient set on every batch and export a random net.
            if !checked_grads && params.is_empty() {
                return Err(
                    "no gradients reached the optimizer (model parameters are not require_grad)"
                        .to_string(),
                );
            }
            checked_grads = true;
            if verbose {
                // Extra stats (only when debugging): a collapsed or untrained
                // network shows `grads=0` and a flat, input-independent `pred`.
                let pd = pred.clone().into_data().convert::<f64>();
                let pv = pd.as_slice().unwrap_or(&[]);
                let mut pmin = f64::INFINITY;
                let mut pmax = f64::NEG_INFINITY;
                let mut psum = 0.0;
                for &v in pv {
                    pmin = pmin.min(v);
                    pmax = pmax.max(v);
                    psum += v;
                }
                let pmean = if pv.is_empty() {
                    0.0
                } else {
                    psum / pv.len() as f64
                };
                println!(
                    "  epoch {}/{epochs} batch {batch_count}: loss {batch_loss:.6} grads={} pred[{pmin:.4},{pmax:.4}] mean {pmean:.4}",
                    epoch + 1,
                    params.len()
                );
            }
            model = optim.step(lr as f64, model, params);
            batch_count += 1;
        }
        let mse = loss_sum / batch_count.max(1) as f64;
        println!("epoch {}/{}: mse={mse:.5}", epoch + 1, epochs);
        if non_finite > 0 {
            eprintln!(
                "warning: {non_finite}/{batch_count} batches produced non-finite loss; training is unstable (try a lower lr)"
            );
        }
        if let Some(prev) = prev_epoch_mse
            && (mse - prev).abs() < f64::EPSILON
        {
            eprintln!(
                "warning: epoch loss did not change ({mse:.5}); training may have stalled (try --debug, a different lr, or --init)"
            );
        }
        prev_epoch_mse = Some(mse);
    }

    // Quantise the trained float weights and write a standard TKN1 v2 file.
    let net = quantize(&model, &arch);
    net.save(out)
        .map_err(|e| format!("cannot save {}: {e}", out.display()))?;
    println!("wrote {} (TKN1 v2, trained on GPU)", out.display());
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
    (v * scale)
        .round()
        .clamp(-(i32::MAX as f32), i32::MAX as f32) as i32
}
fn qi8(v: f32, scale: f32) -> i8 {
    (v * scale).round().clamp(-127.0, 127.0) as i8
}

/// Quantise the trained float weights into a standard TKN1 v2 `Network`.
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
