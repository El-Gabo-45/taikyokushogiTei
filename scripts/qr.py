#!/usr/bin/env python3
"""Print a QR code in the terminal with zero dependencies.

Byte mode, error-correction level L, versions 1-5 (enough for any LAN or
tunnel URL used by scripts/phone.sh). Output uses a white background so the
code scans correctly on both light and dark terminals.
"""

import sys

# (data codewords, ec codewords per block, alignment centres)
VERSIONS = {
    1: (19, 7, []),
    2: (34, 10, [6, 18]),
    3: (55, 15, [6, 22]),
    4: (80, 20, [6, 26]),
    5: (108, 26, [6, 30]),
}


def gf_mul(a, b):
    p = 0
    for _ in range(8):
        if b & 1:
            p ^= a
        hi = a & 0x80
        a = (a << 1) & 0xFF
        if hi:
            a ^= 0x1D
        b >>= 1
    return p


def gf_pow(x, n):
    r = 1
    for _ in range(n):
        r = gf_mul(r, x)
    return r


def rs_generator(degree):
    gen = [1]
    for i in range(degree):
        root = gf_pow(2, i)
        nxt = [0] * (len(gen) + 1)
        for j, g in enumerate(gen):
            nxt[j] ^= g
            nxt[j + 1] ^= gf_mul(g, root)
        gen = nxt
    return gen


def rs_remainder(data, gen):
    ec = [0] * (len(gen) - 1)
    for b in data:
        factor = b ^ ec[0]
        ec = ec[1:] + [0]
        for i in range(len(ec)):
            ec[i] ^= gf_mul(gen[i + 1], factor)
    return ec


def choose_version(text):
    data = text.encode("utf-8")
    for v, (dc, _ec, _al) in VERSIONS.items():
        if 4 + 8 + len(data) * 8 <= dc * 8:
            return v, data
    raise ValueError("URL too long for this QR printer (use a shorter tunnel URL)")


def put(bits, value, n):
    for i in range(n - 1, -1, -1):
        bits.append((value >> i) & 1)


def make_codewords(data, dc, ec_len):
    bits = []
    put(bits, 0b0100, 4)  # byte mode
    put(bits, len(data), 8)
    for b in data:
        put(bits, b, 8)
    put(bits, 0, min(4, dc * 8 - len(bits)))
    while len(bits) % 8:
        bits.append(0)
    codewords = [
        sum(bits[i + j] << (7 - j) for j in range(8))
        for i in range(0, len(bits), 8)
    ]
    pad = 0xEC
    while len(codewords) < dc:
        codewords.append(pad)
        pad ^= 0xEC ^ 0x11
    ec = rs_remainder(codewords, rs_generator(ec_len))
    stream = []
    for b in codewords + ec:
        for i in range(7, -1, -1):
            stream.append((b >> i) & 1)
    return stream


def build_matrix(text, force_mask=None):
    v, data = choose_version(text)
    dc, ec_len, align = VERSIONS[v]
    size = 4 * v + 17
    m = [[False] * size for _ in range(size)]
    fn = [[False] * size for _ in range(size)]

    def finder(r0, c0):
        for dr in range(-1, 8):
            for dc_ in range(-1, 8):
                r, c = r0 + dr, c0 + dc_
                if 0 <= r < size and 0 <= c < size:
                    fn[r][c] = True
                    black = (
                        0 <= dr <= 6
                        and 0 <= dc_ <= 6
                        and (
                            dr in (0, 6)
                            or dc_ in (0, 6)
                            or (2 <= dr <= 4 and 2 <= dc_ <= 4)
                        )
                    )
                    m[r][c] = black

    finder(0, 0)
    finder(0, size - 7)
    finder(size - 7, 0)

    for i in range(8, size - 8):
        if not fn[6][i]:
            m[6][i] = m[i][6] = (i % 2 == 0)
            fn[6][i] = fn[i][6] = True

    for a in align:
        for b in align:
            if (a == 6 and b == 6) or (a == 6 and b == size - 7) or (a == size - 7 and b == 6):
                continue
            for dr in range(5):
                for dc_ in range(5):
                    m[a - 2 + dr][b - 2 + dc_] = (
                        dr in (0, 4) or dc_ in (0, 4) or (dr == 2 and dc_ == 2)
                    )
                    fn[a - 2 + dr][b - 2 + dc_] = True

    # Reserve the format-information modules.
    for i in range(0, 9):
        fn[8][i] = True
        fn[i][8] = True
    for i in range(size - 8, size):
        fn[8][i] = True
        fn[i][8] = True

    stream = make_codewords(data, dc, ec_len)
    idx = 0
    row = size - 1
    upward = True
    for col in range(size - 1, 0, -2):
        if col == 6:
            col = 5
        for i in range(size):
            r = row - i if upward else row + i
            for c in (col, col - 1):
                if not fn[r][c]:
                    if idx < len(stream) and stream[idx]:
                        m[r][c] = True
                    idx += 1
        row = row - (size - 1) if upward else row + (size - 1)
        upward = not upward

    def mask_bit(mask, r, c):
        if mask == 0:
            return (r + c) % 2 == 0
        if mask == 1:
            return r % 2 == 0
        if mask == 2:
            return c % 3 == 0
        if mask == 3:
            return (r + c) % 3 == 0
        if mask == 4:
            return (r // 2 + c // 3) % 2 == 0
        if mask == 5:
            return (r * c) % 2 + (r * c) % 3 == 0
        if mask == 6:
            return ((r * c) % 2 + (r * c) % 3) % 2 == 0
        return ((r + c) % 2 + (r * c) % 3) % 2 == 0

    def penalty(grid):
        score = 0
        # Rule 1: runs of 5+
        for line in grid + [list(col) for col in zip(*grid, strict=False)]:
            run = 1
            for i in range(1, len(line)):
                if line[i] == line[i - 1]:
                    run += 1
                else:
                    if run >= 5:
                        score += 3 + run - 5
                    run = 1
            if run >= 5:
                score += 3 + run - 5
        # Rule 2: 2x2 blocks
        for r in range(size - 1):
            for c in range(size - 1):
                if grid[r][c] == grid[r][c + 1] == grid[r + 1][c] == grid[r + 1][c + 1]:
                    score += 3
        # Rule 3: finder-like patterns
        pat1 = [True, False, True, True, True, False, True, False, False, False, False]
        pat2 = [False, False, False, False, True, False, True, True, True, False, True]
        for line in grid + [list(col) for col in zip(*grid, strict=False)]:
            for i in range(len(line) - 10):
                w = line[i:i + 11]
                if w == pat1 or w == pat2:
                    score += 40
        # Rule 4: dark ratio
        dark = sum(sum(row_) for row_ in grid)
        total = size * size
        k = -(-abs(dark * 20 - total * 10) // total) - 1
        score += max(0, k) * 10
        return score

    best_mask, best_score = 0, None
    for mask in (range(8) if force_mask is None else [force_mask]):
        trial = [row_[:] for row_ in m]
        for r in range(size):
            for c in range(size):
                if not fn[r][c] and mask_bit(mask, r, c):
                    trial[r][c] = not trial[r][c]
        p = penalty(trial)
        if best_score is None or p < best_score:
            best_mask, best_score = mask, p

    for r in range(size):
        for c in range(size):
            if not fn[r][c] and mask_bit(best_mask, r, c):
                m[r][c] = not m[r][c]

    data_bits = 0b01 << 3 | best_mask  # EC level L = 01
    rem = data_bits << 10
    for i in range(14, 9, -1):
        if (rem >> i) & 1:
            rem ^= 0x537 << (i - 10)
    fmt = (data_bits << 10 | rem) ^ 0x5412

    def bit(i):
        return (fmt >> i) & 1 == 1

    for i in range(6):
        m[i][8] = bit(i)
    m[7][8] = bit(6)
    m[8][8] = bit(7)
    m[8][7] = bit(8)
    for i in range(9, 15):
        m[8][14 - i] = bit(i)
    for i in range(8):
        m[8][size - 1 - i] = bit(i)
    for i in range(8, 15):
        m[size - 15 + i][8] = bit(i)
    m[size - 8][8] = True
    return m


def main():
    if len(sys.argv) != 2:
        print("usage: qr.py TEXT", file=sys.stderr)
        sys.exit(2)
    matrix = build_matrix(sys.argv[1])
    quiet = 4
    n = len(matrix)
    WHITE = "\033[48;2;255;255;255m  \033[0m"
    BLACK = "\033[48;2;0;0;0m  \033[0m"
    for r in range(-quiet, n + quiet):
        line = ""
        for c in range(-quiet, n + quiet):
            dark = 0 <= r < n and 0 <= c < n and matrix[r][c]
            line += BLACK if dark else WHITE
        print(line)


if __name__ == "__main__":
    main()
