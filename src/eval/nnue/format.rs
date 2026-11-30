#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_lossless
)]
// The integer/float casts above are intentionally allowed: every cast in this
// module operates on provably-bounded values (square indices < 1296, direction
// indices 0..7, small enums, eval scores), so truncation/sign/wrap/precision
// warnings would only produce noise.

//! TKN1 v2 network file: parsing, validation and writing.
//!
//! Layout (little-endian, no padding, nothing after the last field):
//!
//! ```text
//! "TKN1" | u16 version=2 | [u8;32] arch_hash
//! | u32 kingbuckets=1 | u32 planes | u32 L1 | u32 out_buckets | u32 npiece
//! | u8  class_map[npiece] | u16 thresholds[out_buckets-1]
//! | i16 ft[dims*L1] | i32 ft_bias[L1] | i32 psqt[dims*out_buckets]
//! | i8 fc0[ob*L1*16] | i32 b0[ob*16] | i8 fc1[ob*16*32] | i32 b1[ob*32]
//! | i8 fc2[ob*32]    | i32 b2[ob]
//! ```
//!
//! Matrices are stored `[input][output]` (row-major), per output bucket.
//!
//! `Network::load`/`from_bytes` also accept the same TKN1 image inside a zstd
//! frame (`.tkn.zst`): the frame is decompressed in memory and then goes
//! through this exact parser. Compression is a distribution container, not a
//! different network format or version.

use std::fmt;

use super::arch::{ArchSpec, NUM_THRESHOLDS};
use super::{H1, H2, L1, MAX_BOARD_PIECES, NSQ, Network, OUT_BUCKETS};

/// A byte slice read from a network file.
type ByteResult<'a> = Result<&'a [u8], NnueError>;
/// Boxed integer arrays read from a network file.
type I16Result = Result<Box<[i16]>, NnueError>;
type I32Result = Result<Box<[i32]>, NnueError>;
type I8Result = Result<Box<[i8]>, NnueError>;

pub const MAGIC: &[u8; 4] = b"TKN1";
/// zstd frame magic (`0xFD2FB528` little-endian).
pub const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];
pub const VERSION: u16 = 2;

#[derive(Debug)]
pub enum NnueError {
    Io(std::io::Error),
    /// A zstd-compressed network could not be decompressed.
    Decompression(std::io::Error),
    BadMagic,
    UnsupportedVersion(u16),
    /// The file was produced for a different architecture (class map,
    /// thresholds, dimensions or hash differ from this build).
    ArchMismatch(String),
    Truncated,
    TrailingBytes(usize),
    /// Weights could overflow the i32 accumulators.
    Overflow(String),
}

impl fmt::Display for NnueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NnueError::Io(e) => write!(f, "I/O error: {e}"),
            NnueError::Decompression(e) => {
                write!(f, "cannot decompress zstd-compressed network: {e}")
            }
            NnueError::BadMagic => write!(f, "not a TKN1 network file (bad magic)"),
            NnueError::UnsupportedVersion(v) => {
                write!(
                    f,
                    "unsupported network version {v} (only TKN1 v{VERSION} is accepted)"
                )
            }
            NnueError::ArchMismatch(m) => write!(f, "network does not match this build: {m}"),
            NnueError::Truncated => write!(f, "network file is truncated"),
            NnueError::TrailingBytes(n) => {
                write!(f, "network file has {n} unexpected trailing bytes")
            }
            NnueError::Overflow(m) => write!(f, "network weights can overflow: {m}"),
        }
    }
}

impl std::error::Error for NnueError {}

impl From<std::io::Error> for NnueError {
    fn from(e: std::io::Error) -> Self {
        NnueError::Io(e)
    }
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> ByteResult<'a> {
        let end = self.pos.checked_add(n).ok_or(NnueError::Truncated)?;
        if end > self.buf.len() {
            return Err(NnueError::Truncated);
        }
        let s = &self.buf[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    fn u16(&mut self) -> Result<u16, NnueError> {
        let bytes = self.take(2)?;
        let Ok(arr) = bytes.try_into() else {
            panic!("2 bytes -> u16 is infallible");
        };
        Ok(u16::from_le_bytes(arr))
    }
    fn u32(&mut self) -> Result<u32, NnueError> {
        let bytes = self.take(4)?;
        let Ok(arr) = bytes.try_into() else {
            panic!("4 bytes -> u32 is infallible");
        };
        Ok(u32::from_le_bytes(arr))
    }
    fn i16s(&mut self, n: usize) -> I16Result {
        Ok(self
            .take(n * 2)?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| i16::from_le_bytes(*c))
            .collect())
    }
    fn i32s(&mut self, n: usize) -> I32Result {
        Ok(self
            .take(n * 4)?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| i32::from_le_bytes(*c))
            .collect())
    }
    fn i8s(&mut self, n: usize) -> I8Result {
        Ok(self.take(n)?.iter().map(|&b| b as i8).collect())
    }
}

fn mismatch<T>(what: impl Into<String>) -> Result<T, NnueError> {
    Err(NnueError::ArchMismatch(what.into()))
}

/// Validated fields from a TKN1 file header.
struct Header {
    hash: [u8; 32],
    planes: usize,
    class_map: Vec<u8>,
    thresholds: [u16; NUM_THRESHOLDS],
}

/// Read and validate the fixed header of a TKN1 image.
fn read_and_validate_header(r: &mut Reader<'_>, arch: &ArchSpec) -> Result<Header, NnueError> {
    if r.take(4)? != MAGIC {
        return Err(NnueError::BadMagic);
    }
    let ver = r.u16()?;
    if ver != VERSION {
        return Err(NnueError::UnsupportedVersion(ver));
    }
    let Ok(hash) = r.take(32)?.try_into() else {
        panic!("32 bytes -> [u8; 32] is infallible");
    };
    if hash != arch.arch_hash() {
        return mismatch(
            "architecture hash differs (class map, thresholds or layout changed; retrain and re-export)",
        );
    }
    let (kb, planes, l1, ob, npiece) = (
        r.u32()?,
        r.u32()? as usize,
        r.u32()? as usize,
        r.u32()? as usize,
        r.u32()? as usize,
    );
    if kb != 1 {
        return mismatch(format!("kingbuckets={kb}, expected 1"));
    }
    if planes != arch.planes() || l1 != L1 || ob != OUT_BUCKETS {
        return mismatch(format!("dimensions planes={planes} L1={l1} buckets={ob}"));
    }
    if npiece != arch.class_map.len() {
        return mismatch(format!(
            "class map has {npiece} entries, expected {}",
            arch.class_map.len()
        ));
    }
    let class_map = r.take(npiece)?.to_vec();
    if class_map != arch.class_map {
        return mismatch("class map differs from rules/nnue_arch.json");
    }
    let mut thresholds = [0u16; NUM_THRESHOLDS];
    for t in &mut thresholds {
        *t = r.u16()?;
    }
    if thresholds.as_slice() != arch.thresholds_pieces.as_slice() {
        return mismatch("output-bucket thresholds differ from rules/nnue_arch.json");
    }
    Ok(Header {
        hash,
        planes,
        class_map,
        thresholds,
    })
}

/// Prove all i32 accumulators cannot overflow for any board.
fn verify_no_overflow(ft: &[i16], ft_bias: &[i32], psqt: &[i32]) -> Result<(), NnueError> {
    let max_ft = ft.iter().map(|&w| i64::from(w).abs()).max().unwrap_or(0);
    let max_bias = ft_bias
        .iter()
        .map(|&w| i64::from(w).abs())
        .max()
        .unwrap_or(0);
    if MAX_BOARD_PIECES as i64 * max_ft + max_bias >= 1 << 31 {
        return Err(NnueError::Overflow(
            "feature-transformer accumulator".into(),
        ));
    }
    // PSQT: at most MAX_BOARD_PIECES features are active, so the worst case of
    // one bucket is the sum of its largest MAX_BOARD_PIECES magnitudes. It must
    // stay below 2^30 so the difference of both perspectives fits in an i32.
    for b in 0..OUT_BUCKETS {
        let mut col: Vec<i64> = psqt
            .iter()
            .skip(b)
            .step_by(OUT_BUCKETS)
            .map(|&w| i64::from(w).abs())
            .collect();
        let k = MAX_BOARD_PIECES.min(col.len());
        col.select_nth_unstable_by(k - 1, |a, b| b.cmp(a));
        if col[..k].iter().sum::<i64>() >= 1 << 30 {
            return Err(NnueError::Overflow(format!(
                "PSQT accumulator of bucket {b}"
            )));
        }
    }
    Ok(())
}

impl Network {
    /// Parse a network image against `arch`.
    ///
    /// Raw TKN1 v2 and zstd-compressed TKN1 (`.tkn.zst`) are accepted. The
    /// zstd frame is decompressed in memory first, then validated by the same
    /// TKN1 parser. The canonical format remains raw TKN1; compression is only
    /// a distribution/transport container.
    /// # Errors
    ///
    /// Returns an error describing the failure.
    pub fn from_bytes_with_arch(bytes: &[u8], arch: &ArchSpec) -> Result<Network, NnueError> {
        if bytes.starts_with(&ZSTD_MAGIC) {
            #[cfg(feature = "net-zstd")]
            {
                let decoded = zstd::stream::decode_all(bytes).map_err(NnueError::Decompression)?;
                return Self::from_tkn1_bytes_with_arch(&decoded, arch);
            }
            #[cfg(not(feature = "net-zstd"))]
            {
                return Err(NnueError::Decompression(std::io::Error::new(
                    std::io::ErrorKind::Unsupported,
                    "zstd networks need the `net-zstd` feature",
                )));
            }
        }
        Self::from_tkn1_bytes_with_arch(bytes, arch)
    }

    /// Parse and validate a raw TKN1 v2 image against `arch`.
    fn from_tkn1_bytes_with_arch(bytes: &[u8], arch: &ArchSpec) -> Result<Network, NnueError> {
        let mut r = Reader { buf: bytes, pos: 0 };
        let header = read_and_validate_header(&mut r, arch)?;

        let dims = header.planes * NSQ;
        let ft = r.i16s(dims * L1)?;
        let ft_bias = r.i32s(L1)?;
        let psqt = r.i32s(dims * OUT_BUCKETS)?;
        let fc0_w = r.i8s(OUT_BUCKETS * L1 * H1)?;
        let fc0_b = r.i32s(OUT_BUCKETS * H1)?;
        let fc1_w = r.i8s(OUT_BUCKETS * H1 * H2)?;
        let fc1_b = r.i32s(OUT_BUCKETS * H2)?;
        let fc2_w = r.i8s(OUT_BUCKETS * H2)?;
        let fc2_b = r.i32s(OUT_BUCKETS)?;
        if r.pos != bytes.len() {
            return Err(NnueError::TrailingBytes(bytes.len() - r.pos));
        }

        verify_no_overflow(&ft, &ft_bias, &psqt)?;

        Ok(Network {
            planes: header.planes,
            class_map: header.class_map,
            thresholds: header.thresholds,
            arch_hash: header.hash,
            eval_limit: arch.eval_limit,
            tt_salt: super::next_tt_salt(),
            ft,
            ft_bias,
            psqt,
            fc0_w,
            fc0_b,
            fc1_w,
            fc1_b,
            fc2_w,
            fc2_b,
        })
    }

    /// Parse a network image against the architecture compiled into this build.
    ///
    /// Accepts raw TKN1 v2 and zstd-compressed TKN1 (`.tkn.zst`).
    /// # Errors
    ///
    /// Returns an error describing the failure.
    pub fn from_bytes(bytes: &[u8]) -> Result<Network, NnueError> {
        Network::from_bytes_with_arch(bytes, ArchSpec::embedded())
    }

    /// Load a network file.
    ///
    /// Accepts a raw `.tkn` file or a zstd-compressed `.tkn.zst` file. The
    /// format is detected from the file contents (magic bytes), not from the
    /// extension, so renaming either file does not change how it is decoded.
    /// Never falls back to random weights: any problem is reported as an
    /// error.
    /// # Errors
    ///
    /// Returns an error describing the failure.
    pub fn load(path: impl AsRef<std::path::Path>) -> Result<Network, NnueError> {
        Network::from_bytes(&std::fs::read(path)?)
    }

    /// Serialise to the TKN1 v2 layout.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut o = Vec::with_capacity(self.ft.len() * 2 + self.psqt.len() * 4 + 4096);
        o.extend_from_slice(MAGIC);
        o.extend_from_slice(&VERSION.to_le_bytes());
        o.extend_from_slice(&self.arch_hash);
        for v in [
            1u32,
            self.planes as u32,
            L1 as u32,
            OUT_BUCKETS as u32,
            self.class_map.len() as u32,
        ] {
            o.extend_from_slice(&v.to_le_bytes());
        }
        o.extend_from_slice(&self.class_map);
        for t in &self.thresholds {
            o.extend_from_slice(&t.to_le_bytes());
        }
        for w in &self.ft {
            o.extend_from_slice(&w.to_le_bytes());
        }
        for w in self.ft_bias.iter().chain(self.psqt.iter()) {
            o.extend_from_slice(&w.to_le_bytes());
        }
        o.extend(self.fc0_w.iter().map(|&w| w as u8));
        for w in &self.fc0_b {
            o.extend_from_slice(&w.to_le_bytes());
        }
        o.extend(self.fc1_w.iter().map(|&w| w as u8));
        for w in &self.fc1_b {
            o.extend_from_slice(&w.to_le_bytes());
        }
        o.extend(self.fc2_w.iter().map(|&w| w as u8));
        for w in &self.fc2_b {
            o.extend_from_slice(&w.to_le_bytes());
        }
        o
    }

    /// Write the raw TKN1 v2 layout.
    ///
    /// The output is never compressed; compress it externally (for example
    /// with `zstd`) if a smaller distribution asset is wanted.
    /// # Errors
    ///
    /// Returns an error describing the failure.
    pub fn save(&self, path: impl AsRef<std::path::Path>) -> Result<(), NnueError> {
        std::fs::write(path, self.to_bytes())?;
        Ok(())
    }
}
