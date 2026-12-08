use taikyokushogi::{Board, Move};
pub(super) fn file_char(col: usize) -> char {
    if col < 26 {
        char::from(b'a' + u8::try_from(col).unwrap_or(25))
    } else {
        char::from(b'A' + u8::try_from(col - 26).unwrap_or(9))
    }
}

pub(super) fn parse_file(c: char) -> Option<usize> {
    if c.is_ascii_lowercase() {
        let v = c as usize - 'a' as usize;
        if v < 26 { Some(v) } else { None }
    } else if c.is_ascii_uppercase() {
        let v = c as usize - 'A' as usize;
        if v < 10 { Some(v + 26) } else { None }
    } else {
        None
    }
}

/// Algebraic `f19` or numeric `18,17` (row,col 1-based) -> (row, col).
pub(super) fn parse_square(tok: &str) -> Option<(usize, usize)> {
    let tok = tok.trim();
    if let Some((r, c)) = tok.split_once(',') {
        let row: usize = r.trim().parse().ok()?;
        let col: usize = c.trim().parse().ok()?;
        return if (1..=36).contains(&row) && (1..=36).contains(&col) {
            Some((row - 1, col - 1))
        } else {
            None
        };
    }
    let mut chars = tok.chars();
    let file = parse_file(chars.next()?)?;
    let rank: usize = chars.as_str().parse().ok()?;
    if (1..=36).contains(&rank) {
        Some((rank - 1, file))
    } else {
        None
    }
}

pub(super) fn sq_name(row: usize, col: usize) -> String {
    format!("{}{}", file_char(col), row + 1)
}

pub(super) fn move_name(m: &Move) -> String {
    let r = m.raw();
    let mut s = format!(
        "{}{}",
        sq_name((r.from_sq / 36) as usize, (r.from_sq % 36) as usize),
        sq_name((r.to_sq / 36) as usize, (r.to_sq % 36) as usize)
    );
    if r.promotion {
        s.push('+');
    }
    s
}

/// Match a user move string against the legal move list.
///
/// Accepts the same spellings as the USI front-end and the library parser:
/// `f19f20`, `f19-f20`, `f19f20+`, the igui forms `c5c5` / `c5=c5`, and the
/// numeric form `19,6-20,6`. When several legal moves share a from/to pair
/// (lion mid-captures, igui victims, range captures) the most valuable
/// combined capture is chosen — the same rule the engine uses when it prints
/// `bestmove`.
///
/// Returns Err with a helpful message on failure.
pub(super) fn parse_move(board: &Board, s: &str) -> Result<Move, String> {
    let s = s.trim();
    let promo_suffix = s.ends_with('+');
    let body = s.trim_end_matches('+').trim();
    if body.is_empty() {
        return Err("empty move".into());
    }

    let (from, to) = if body.contains(',') {
        // numeric form: `row,col-row,col` (also tolerate spaces instead of the dash)
        let cleaned = body.replace('-', " ");
        let nums: Vec<usize> = cleaned
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|p| !p.is_empty())
            .map(|p| p.trim().parse().map_err(|_| format!("bad number `{p}`")))
            .collect::<Result<_, _>>()?;
        if nums.len() != 4 {
            return Err(format!(
                "numeric moves need 4 numbers: `row,col-row,col`, got `{body}`"
            ));
        }
        for n in &nums {
            if *n < 1 || *n > 36 {
                return Err(format!("square `{n}` is off the 36x36 board"));
            }
        }
        ((nums[0] - 1, nums[1] - 1), (nums[2] - 1, nums[3] - 1))
    } else {
        // algebraic: letter + digits, letter + digits. `=` is an explicit
        // igui separator; dashes are ignored.
        let (a, b) = if let Some((a, b)) = body.split_once('=') {
            (a.trim().to_string(), b.trim().to_string())
        } else {
            let body = body.replace('-', "");
            let mut segments = Vec::new();
            let mut cur = String::new();
            for ch in body.chars() {
                if !cur.is_empty()
                    && parse_file(ch).is_some()
                    && cur.chars().last().is_some_and(|c| c.is_ascii_digit())
                {
                    segments.push(cur.clone());
                    cur.clear();
                }
                cur.push(ch);
            }
            segments.push(cur);
            if segments.len() != 2 {
                return Err(format!("cannot parse move `{s}` (expected e.g. `f19f20`)"));
            }
            (segments[0].clone(), segments[1].clone())
        };
        (
            parse_square(&a).ok_or_else(|| format!("bad square `{a}`"))?,
            parse_square(&b).ok_or_else(|| format!("bad square `{b}`"))?,
        )
    };

    let legal = board.legal_moves();
    let mut matching: Vec<Move> = legal
        .iter()
        .filter(|m| {
            let r = m.raw();
            let f = (r.from_sq as usize / 36, r.from_sq as usize % 36);
            let t = (r.to_sq as usize / 36, r.to_sq as usize % 36);
            f == from && t == to
        })
        .copied()
        .collect();

    if matching.is_empty() {
        // helpful hint: moves FROM that square
        let from_moves: Vec<String> = legal
            .iter()
            .filter(|m| {
                let r = m.raw();
                (r.from_sq as usize / 36, r.from_sq as usize % 36) == from
            })
            .take(8)
            .map(move_name)
            .collect();
        return Err(if from_moves.is_empty() {
            format!("no legal moves from {}", sq_name(from.0, from.1))
        } else {
            format!(
                "`{}` is not legal. Moves from {}: {}",
                s,
                sq_name(from.0, from.1),
                from_moves.join(", ")
            )
        });
    }

    // from == to is an igui (capture without moving). Elsewhere a plain move
    // wins over an igui variant if both somehow match.
    if from == to {
        matching.retain(|m| m.raw().is_igui);
        if matching.is_empty() {
            return Err(format!("no igui move matches `{s}`"));
        }
    } else {
        let plain: Vec<Move> = matching
            .iter()
            .copied()
            .filter(|m| !m.raw().is_igui)
            .collect();
        if !plain.is_empty() {
            matching = plain;
        }
    }

    // When both promoting and non-promoting variants exist the `+` decides.
    let promo_variants = matching.iter().filter(|m| m.raw().promotion).count();
    if promo_variants > 0 && promo_variants < matching.len() {
        matching.retain(|m| m.raw().promotion == promo_suffix);
        if matching.is_empty() {
            return Err(format!(
                "`{s}`: add `+` to promote, remove it to keep the piece"
            ));
        }
    }

    // Still ambiguous (lion mid square, igui victim, range capture): prefer
    // the most valuable combined capture; ties keep generation order.
    if matching.len() > 1 {
        matching.sort_by_key(|m| {
            let r = m.raw();
            -(i64::from(r.caps_value)
                + i64::from(taikyokushogi::piece_info_by_id(r.captured_piece).value)
                + i64::from(taikyokushogi::piece_info_by_id(r.mid_piece).value))
        });
    }
    Ok(matching[0])
}

// ── Command execution ───────────────────────────────────────────
