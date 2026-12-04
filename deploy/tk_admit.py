#!/usr/bin/env python3
"""deploy/tk_admit.py — admission gate for exported NNUE networks.

Plays real head-to-head USI matches between candidate and baseline networks.
Pass the same USI engine path twice and set the two network options to compare
networks with the engine's TAIKYOKU_NET environment variable.

    python3 deploy/tk_admit.py --candidate target/release/taikyokushogi-usi \\
        --baseline target/release/taikyokushogi-usi --candidate-net net.tkn \\
        --baseline-net base.tkn --min-elo 0 --val-games 20 --depth 3

The admission uses a lightweight in-Python board (Betza piece movement +
Taikyoku shogi startpos) so the measurement is real instead of a hardcoded
0.0 placeholder.
"""
import argparse
import math
import os
import queue
import subprocess
import sys
import threading
import time
from pathlib import Path

# Taikyoku shogi startpos (12 ranks; black rows 24-35, white mirrored).
SETUP_RANKS = [
    "L  TS RR W  DM ML LO BC HR FR ED CD FT Q  RS LG G  K  CP G  RG RS Q  FT WO ED FR HR BC LO MR DM W  RR WT L",
    "RV WE TD FS CO RA FO MS RP RU SS GR RT BA BD WR S  NK DE S  GU YA BA RT GR SS RU RP MS FO RA CO FS TD FG RV",
    "GC SI RN RW BG RO LT LE BO WD FP RB OK PC WA FI C  KM PM C  FI WA PC OK RB FP WD BO RI TT RO BG RW RN SI GC",
    "SV VE N  PI CG PG H  O  CN SA SR GL LN CT GS VD WL GG VG WL VD GS CT LN GL SR SA CN O  H  PG CG PI N  VE SV",
    "CI CE B  R  WF FC MF VT SO LS CL CR RH HE VO GD GO DV DS GO GD VO HE RH CR CL LS SO VT MF FC WF R  B  CE CI",
    "WC WH DL SM PR WB FL EG FD PS FY ST BI WG F  KR CA GT LL HM PH F  WG BI ST FY PS FD EG FL WB PR SM DR WH WC",
    "TC VW SX DO FH VB AB EW WI CK OM CC WS ES VS NT TF PE MT TF NT VS SU NB CC OM CK WI EW AB VB FH DO SX VW TC",
    "EC BL EB HO OW CM CS SW BM BT OC SF BB OR SQ SN RD LI FE RD SN SQ OR BB SF OC BT BM SW CS CM OW HO EB VI EC",
    "CH SL VR WN RE M  SD HS GN OS EA BS SG LP T  BE I  GM GE I  BE T  LP SG BS EA OS GN HS SD M  RE WN VR SL CH",
    "LC MK VM OX LB VP VH BN DH DK SE HF EL SP VL TG SC LD DG SC TG VL SP EL HF SE DK DH BN VH VP LB OX VM MK RC",
    "P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P",
    ".  .  .  .  .  D  .  .  .  .  GB .  .  .  .  D  .  .  .  .  .  .  .  D  .  .  .  .  GB .  .  .  .  D  .  .",
]

PIECE_DATA = {
    '+ADR': [None, 6000, False, None],
    '+BBR': ['BbR2sR3fR', 5000, False, None],
    '+BEY': ['K', 2000, False, None],
    '+BSP': [None, 9000, False, None],
    '+CBG': ['bR2sR3fRfB5', 5000, False, None],
    '+CCH': ['WfBvR', 5000, False, None],
    '+CDR': ['vRbB', 4000, False, None],
    '+CEL': ['FvR', 4000, False, None],
    '+CNG': ['bR2sR3fQ', 5500, False, None],
    '+CVL': ['RfB', 5500, False, None],
    '+DDR': ['lR2vrRfrB', 5000, False, None],
    '+DSP': ['WfrFflBbB', 4500, False, None],
    '+DTI': ['bR2fsRflB', 5000, False, None],
    '+DTU': ['KfrBbB', 4500, False, None],
    '+EKI': ['R2B', 4000, False, None],
    '+FB': ['WfsRfB', 5000, False, None],
    '+FBI': [None, 6000, False, None],
    '+FBR': ['WfQ', 6000, False, None],
    '+FCK': ['fFsWfR', 4000, False, None],
    '+FCR': [None, 8000, True, None],
    '+FDG': ['FsR2vRfB', 5000, False, None],
    '+FDR': ['BbsR', 5000, False, None],
    '+FFI': [None, 10000, False, None],
    '+FFR': ['sQvR5', 8000, False, None],
    '+FHK': ['BfW', 5000, False, None],
    '+FHO': ['fBfsR', 4500, False, None],
    '+FLE': ['fBsbR', 4500, False, None],
    '+FOI': ['vQW', 6000, False, None],
    '+FOW': ['B3fsR2', 3500, False, None],
    '+FOX': ['fBfsR', 4500, False, None],
    '+FPI': ['fBfsR', 4500, False, None],
    '+FSE': ['vRbB', 4000, False, None],
    '+FSG': ['KvR', 3500, False, None],
    '+FST': ['Q', 10000, False, None],
    '+FTI': ['fRbR2', 4000, False, None],
    '+FWI': ['fFbR2fR', 4000, False, None],
    '+FWO': ['fBfsR', 4500, False, None],
    '+GBR': ['WfQ', 6000, False, None],
    '+GDE': [None, 8000, False, None],
    '+GEA': [None, 9000, False, None],
    '+GEL': [None, 9000, False, None],
    '+GFO': ['vRfB', 4500, False, None],
    '+GHK': [None, 8000, False, None],
    '+GLE': ['bWsR2fRfB3', 4500, False, None],
    '+GSH': ['RbB2fB5', 6000, False, None],
    '+GSW': ['R', 5000, False, None],
    '+GTI': ['WbsR', 4000, False, None],
    '+GWH': ['BbR', 5500, False, None],
    '+GWI': ['FsW3vWW', 3500, False, None],
    '+HHO': [None, 4000, False, None],
    '+HRI': ['WsQ', 6000, False, None],
    '+HT': ['Q4', 5000, False, None],
    '+HTK': [None, 8000, False, None],
    '+KTE': [None, 8000, False, None],
    '+LAR': ['KlQ', 6000, False, None],
    '+LBG': ['fBvRsR5', 6000, False, None],
    '+LDG': ['bWfRbrB', 4000, False, None],
    '+LIC': ['lWbBfrB', 4500, False, None],
    '+LKI': ['Q5', 6000, False, None],
    '+MBI': ['vRfB', 4000, False, None],
    '+MCR': [None, 9000, False, None],
    '+MTA': ['BfsR5', 6000, False, None],
    '+MUG': ['vRfB', 4000, False, None],
    '+MWI': ['BbR', 5000, False, None],
    '+POX': ['FvR', 4000, False, None],
    '+PPR': ['bB2fB3sR5vR', 6000, False, None],
    '+PWO': ['K', 2000, False, None],
    '+RAR': ['KrQ', 6000, False, None],
    '+RBI': ['sR2bB2vR', 4500, False, None],
    '+RBO': ['KsR', 3500, False, None],
    '+RDG': ['bWfRblB', 4000, False, None],
    '+RDM': [None, 7000, False, None],
    '+RDR': ['fsQbR5', 6000, False, None],
    '+RHK': ['fFsWfR', 4000, False, None],
    '+RIC': ['rWbBflB', 4500, False, None],
    '+RLE': ['bR2sR3fR', 4500, False, None],
    '+ROX': ['bR2fsRfB', 5000, False, None],
    '+RTI': ['vRsR2', 4000, False, None],
    '+RUB': ['fsK', 2500, False, None],
    '+SBR': ['bR2fsQ', 5500, False, None],
    '+SCH': ['RfB', 6000, False, None],
    '+SEA': ['Q', 10000, False, None],
    '+SPE': ['BsR5', 6000, False, None],
    '+SPG': ['bR2sR3fR', 4500, False, None],
    '+SPT': [None, 8000, False, None],
    '+SWG': ['bWfQ3', 3500, False, None],
    '+THR': ['bsR4fQ', 5500, False, None],
    '+TRT': [None, 7000, False, None],
    '+TSO': ['bWfR2fB', 3500, False, None],
    '+WHR': ['sR2fB2vR', 4000, False, None],
    '+WST': ['fBsbR', 4500, False, None],
    '+WST2': ['fB2vR', 3500, False, None],
    'AB': ['sK', 1600, False, '+FB'],
    'B': ['B', 4500, False, 'DH'],
    'BA': [None, 4000, False, '+FBR'],
    'BB': ['sK', 1600, False, '+FSG'],
    'BC': ['B2fsR2', 2800, False, 'BO'],
    'BD': ['fB3bsW', 2500, False, '+HT'],
    'BE': ['bWsR2fQ', 3000, False, '+SBR'],
    'BG': [None, 12000, True, '+RDM'],
    'BI': ['fFbsW', 1400, False, 'VS'],
    'BL': ['sR2vRfrB', 4000, False, '+DDR'],
    'BM': ['sK', 1600, False, '+FSG'],
    'BN': ['fB5bWsR3fR7', 4500, False, '+CNG'],
    'BO': ['B3sR2fR3', 3500, False, '+BBR'],
    'BS': ['bWsR2fQ', 3000, False, '+RBO'],
    'BT': ['FbWsW', 1800, False, '+FSG'],
    'C': ['vWfF', 2500, False, 'SM'],
    'CA': [None, 5000, False, 'HM'],
    'CC': ['fFbsW', 1400, False, '+WST'],
    'CD': ['R2B', 4000, False, None],
    'CE': ['sWfF3vWW', 3000, False, '+SEA'],
    'CG': ['bFfR4', 2500, False, '+FCK'],
    'CH': ['sR2vQ', 5000, False, '+HTK'],
    'CI': ['fFsR2vR', 3500, False, '+WHR'],
    'CK': ['sWfF', 1200, False, '+RHK'],
    'CL': ['BWbR', 5000, False, 'GD'],
    'CM': ['vWfF', 1500, False, 'VS'],
    'CN': ['B3R', 4500, False, 'SD'],
    'CO': ['B3fsR2', 3000, False, '+FOW'],
    'CP': ['K', 50000, True, 'K'],
    'CR': ['fB3vR', 3500, False, '+CEL'],
    'CS': ['F', 1200, False, 'DH'],
    'CT': ['B3fsR3', 3200, False, 'CO'],
    'D': ['fWfF', 600, False, '+MUG'],
    'DE': ['fsK', 3000, False, 'CP'],
    'DG': [None, 5000, False, 'LD'],
    'DH': ['WB', 6000, False, 'HF'],
    'DK': ['RF', 6000, False, 'EL'],
    'DL': ['bWfR', 2500, False, '+LDG'],
    'DM': ['vR2sQ', 7000, False, '+FFR'],
    'DO': ['R2', 1500, False, 'CD'],
    'DR': ['bWfR', 2500, False, '+RDG'],
    'DS': ['WfrFbF', 2500, False, '+BSP'],
    'DV': ['WflFbF', 2500, False, '+KTE'],
    'EA': ['vW', 700, False, 'WE'],
    'EB': ['R2', 1500, False, 'CD'],
    'EC': ['WvR', 3000, False, '+RBI'],
    'ED': ['fFbWfR2bB', 3500, False, None],
    'EG': ['B2fsW', 2500, False, 'EL'],
    'EL': [None, 7000, False, '+GEA'],
    'ES': ['sWvW2fF', 2000, False, 'LN'],
    'EW': ['fFfsW', 1400, False, '+PWO'],
    'F': ['fFvR3', 3500, False, 'GG'],
    'FC': [None, 2000, False, 'R'],
    'FD': ['A', 1500, False, 'DK'],
    'FE': [None, 9000, False, None],
    'FG': ['Q2', 3500, False, '+EKI'],
    'FH': ['B2', 2000, False, 'Q'],
    'FI': ['RbB2fB4', 5500, False, 'KM'],
    'FL': ['vK', 1800, False, 'B'],
    'FO': ['fsR3fBbR', 4500, False, '+THR'],
    'FP': ['FsR2vRfB', 4500, False, '+FDG'],
    'FR': ['BvR5sR', 6000, False, 'Q'],
    'FS': ['bWfB', 2000, False, 'R'],
    'FT': ['vQsR5', 6000, False, 'Q'],
    'FY': ['vWfF', 1500, False, 'SW'],
    'G': ['WfF', 3000, False, 'R'],
    'GB': ['vW', 400, False, 'DE'],
    'GC': ['FsR2vR', 3500, False, '+PPR'],
    'GD': ['BvR3', 5000, False, '+ADR'],
    'GE': ['RbB3fB', 5500, False, None],
    'GG': [None, 20000, True, None],
    'GL': ['fBbB2', 3000, False, 'WH'],
    'GM': [None, 7000, False, None],
    'GN': ['fB2', 1000, False, 'WE'],
    'GO': [None, 5000, False, '+FBI'],
    'GR': ['R3B', 5000, False, 'WO'],
    'GS': [None, 5000, False, '+FST'],
    'GT': [None, 6000, False, '+SPT'],
    'GU': ['R3', 2500, False, '+HT'],
    'H': ['fFbWfR3', 2800, False, '+FHO'],
    'HE': ['bWfB', 2000, False, '+TSO'],
    'HF': [None, 7000, False, '+GHK'],
    'HM': [None, 5000, False, None],
    'HO': ['sR2vRfB', 3500, False, '+CVL'],
    'HR': [None, 4000, False, 'FR'],
    'HS': ['bWsR3fQ', 3500, False, 'HR'],
    'I': ['fWfF', 1000, False, 'WE'],
    'K': ['Q2', 100000, True, None],
    'KM': [None, 6000, False, None],
    'KR': ['FvWsD', 2500, False, 'GO'],
    'L': ['fR', 2000, False, 'WH'],
    'LB': ['bWsR2fRfB5', 4000, False, '+LBG'],
    'LC': ['lWfRfrBblB', 4000, False, '+LIC'],
    'LD': [None, 8000, False, '+GEL'],
    'LE': ['lR2rQ', 5000, False, 'VI'],
    'LG': ['rFvWrW', 2500, False, '+LAR'],
    'LI': [None, 9000, False, None],
    'LL': [None, 5500, False, '+TRT'],
    'LN': [None, 8000, False, '+FFI'],
    'LO': [None, 5000, False, None],
    'LP': ['bWsR2fRfB3', 3500, False, '+RLE'],
    'LS': ['RfB2bF', 4000, False, 'RS'],
    'LT': ['FrQ', 4000, False, 'TS'],
    'M': ['fB3vW', 2000, False, '+MTA'],
    'MF': [None, 5500, False, 'HF'],
    'MK': ['bWfFsR', 2500, False, 'SL'],
    'ML': [None, 6000, False, 'EL'],
    'MR': [None, 6000, False, 'EL'],
    'MS': ['fB3fWsR2bR4', 3500, False, 'GS'],
    'MT': [None, 6000, False, None],
    'N': ['ffN', 1500, False, 'SL'],
    'NB': ['vWsW2fF', 2000, False, 'WO'],
    'NK': ['fsK', 2500, False, 'SD'],
    'NT': ['FfW', 1800, False, '+BEY'],
    'O': ['fFbWfR3', 2800, False, '+FOX'],
    'OC': ['fR', 2000, False, '+POX'],
    'OK': ['B2sW', 2000, False, 'LO'],
    'OM': ['FbW', 1500, False, '+MWI'],
    'OR': ['fWbF', 1200, False, '+MBI'],
    'OS': ['bWsR3fQ', 3500, False, '+ROX'],
    'OW': ['fWbF', 1200, False, 'CE'],
    'OX': ['BvR', 5000, False, '+FOI'],
    'P': ['fW', 500, False, 'G'],
    'PC': [None, 4000, False, 'LO'],
    'PE': [None, 7000, False, None],
    'PG': ['fFbWfR3', 2800, False, 'FP'],
    'PH': ['WA', 2500, False, 'GO'],
    'PI': ['bR2fB4', 2500, False, '+FPI'],
    'PM': [None, 6000, False, None],
    'PR': ['B2sW', 2000, False, 'SQ'],
    'PS': ['sfW2bW1fF', 1500, False, 'HM'],
    'Q': ['Q', 10000, False, 'GG'],
    'R': ['R', 5000, False, 'DK'],
    'RA': ['WbsRFbB', 4000, False, 'GD'],
    'RB': ['FsWfW2', 2000, False, 'FR'],
    'RC': ['rWfRflBbrB', 4000, False, '+RIC'],
    'RD': ['W', 1200, False, 'GD'],
    'RE': ['fFbWfR3', 2800, False, '+HRI'],
    'RG': ['lFvWlW', 2500, False, '+RAR'],
    'RH': ['WfBvR', 4500, False, '+CCH'],
    'RI': ['rR2lQ', 5000, False, 'BL'],
    'RN': ['bR2sRfB', 4000, False, '+FST'],
    'RO': [None, 12000, True, '+FCR'],
    'RP': ['bWfRblB', 3500, False, '+FLE'],
    'RR': ['bKfQ', 4000, False, 'TF'],
    'RS': ['B2R', 4000, False, 'CN'],
    'RT': ['bWfRbrB', 3500, False, '+FTI'],
    'RU': ['bWfRblB', 3500, False, '+FSE'],
    'RV': ['vR', 2500, False, 'W'],
    'RW': ['fWfBsR', 3500, False, '+FWO'],
    'S': ['FfW', 2800, False, 'VM'],
    'SA': ['KsR', 3000, False, '+FBI'],
    'SC': ['fB3bWsR3fR5', 4000, False, '+CBG'],
    'SD': ['B3R', 4500, False, 'GE'],
    'SE': ['bWfF', 1200, False, '+SWG'],
    'SF': ['FsR', 2500, False, 'SI'],
    'SG': ['fF', 800, False, 'WE'],
    'SI': ['fsR', 3000, False, '+RDR'],
    'SL': ['bWfR2sR', 3000, False, 'WB'],
    'SM': ['WsR', 3000, False, '+FBI'],
    'SN': ['vWbF', 1500, False, '+CDR'],
    'SO': ['WfBvR', 4000, False, '+CVL'],
    'SP': ['WfR', 3000, False, '+SPG'],
    'SQ': ['R', 5000, False, '+SCH'],
    'SR': ['fB2bB', 3000, False, 'W'],
    'SS': ['bWfR3sR', 3500, False, '+GSH'],
    'ST': ['fWbF', 1200, False, '+FHK'],
    'SU': ['sWvW2fF', 2000, False, 'GO'],
    'SV': ['bFfB2vR', 3500, False, '+GWI'],
    'SW': ['WsR', 3000, False, '+GSW'],
    'SX': ['frFblFsR', 2800, False, 'OX'],
    'T': ['bWfF', 900, False, 'WE'],
    'TC': ['frFblFvR', 3000, False, '+RTI'],
    'TD': ['fB5bsW', 3000, False, 'GR'],
    'TF': [None, 6000, False, '+MCR'],
    'TG': ['fR', 2000, False, '+GTI'],
    'TS': ['KfrBblB', 4000, False, '+DTU'],
    'TT': ['FlQ', 4000, False, 'WT'],
    'VB': ['fB2fsW', 2000, False, '+GBR'],
    'VD': [None, 6000, True, 'GD'],
    'VE': ['bWsR2fR', 3000, False, '+FBR'],
    'VG': [None, 15000, True, 'GG'],
    'VH': ['fFbWfR', 2500, False, 'DH'],
    'VI': ['KflBbrB', 4000, False, '+DSP'],
    'VL': ['WfFfR', 3000, False, '+GLE'],
    'VM': ['WvR', 3000, False, 'OX'],
    'VO': ['vWfB', 2500, False, 'OX'],
    'VP': ['bFbWfR', 2500, False, '+LKI'],
    'VR': ['bWfR2sR', 3000, False, 'CH'],
    'VS': ['FfW', 1800, False, '+RUB'],
    'VT': ['fRbR2', 2500, False, '+FTI'],
    'VW': ['sWbR3fR', 3000, False, 'RW'],
    'W': ['BbR', 5000, False, '+GWH'],
    'WA': ['RfB2bB4', 5500, False, 'PM'],
    'WB': ['FsR2vR', 3500, False, '+GDE'],
    'WC': ['flFbrFvR', 3000, False, '+WST2'],
    'WD': ['FfBbrBsR', 4000, False, '+FDR'],
    'WE': ['Q2', 3500, False, '+EKI'],
    'WF': ['flFbrFsR', 2500, False, '+FWO'],
    'WG': ['fB3vW', 2000, False, 'VG'],
    'WH': ['vRfB', 4000, False, '+GFO'],
    'WI': ['fFbR2fR', 2500, False, '+HHO'],
    'WL': ['sR2bB2vRfB', 4500, False, '+SPE'],
    'WN': ['sfW2bW1fF', 1500, False, '+FWI'],
    'WO': [None, 5000, False, None],
    'WR': ['B3', 2500, False, '+HT'],
    'WS': ['sWvW2fF', 2000, False, 'LD'],
    'WT': ['vR2sRflB', 4000, False, '+DTI'],
    'YA': ['fFbWsR3', 2500, False, '+HT'],
}

# ── Lightweight Betza-based move generation (in-Python board) ─────────────
_STEP = {
    'W': [(-1,0),(1,0),(0,-1),(0,1)],
    'F': [(-1,-1),(-1,1),(1,-1),(1,1)],
    'D': [(-2,0),(2,0),(0,-2),(0,2)],
    'N': [(-2,-1),(-2,1),(-1,-2),(-1,2),(1,-2),(1,2),(2,-1),(2,1)],
    'A': [(-2,-2),(-2,2),(2,-2),(2,2)],
    'K': [(-1,-1),(-1,0),(-1,1),(0,-1),(0,1),(1,-1),(1,0),(1,1)],
}
_SLIDE = {
    'R': [(-1,0),(1,0),(0,-1),(0,1)],
    'B': [(-1,-1),(-1,1),(1,-1),(1,1)],
    'Q': [(-1,-1),(-1,0),(-1,1),(0,-1),(0,1),(1,-1),(1,0),(1,1)],
}

def _passes(dr, dc, mods, color):
    if not mods:
        return True
    fwd_dr = -1 if color == 0 else 1
    right_dc = 1 if color == 0 else -1
    for m in mods:
        if m == 'f' and dr == fwd_dr:
            return True
        if m == 'b' and dr == -fwd_dr:
            return True
        if m == 'r' and dc == right_dc:
            return True
        if m == 'l' and dc == -right_dc:
            return True
        if m == 'v' and dc == 0:
            return True
        if m == 's' and dr == 0:
            return True
    return False

def betza_moves(betza, color):
    if not betza:
        return []
    out = []
    i = 0
    n = len(betza)
    while i < n:
        ch = betza[i]
        i += 1
        mods = []
        while i < n and betza[i] in 'fblrvsn':
            mods.append(betza[i])
            i += 1
        rng = 0
        while i < n and betza[i].isdigit():
            rng = rng*10 + int(betza[i])
            i += 1
        base = None
        if ch in _STEP:
            base = ('step', _STEP[ch], 1)
        elif ch in _SLIDE:
            base = ('slide', _SLIDE[ch], rng or 0)
        elif ch == '=':
            continue
        else:
            continue
        kind, drcs, maxrng = base
        for (dr, dc) in drcs:
            if _passes(dr, dc, mods, color):
                out.append((dr, dc, kind == 'slide', maxrng))
    return out

BLACK = 0
WHITE = 1
N = 36
PROMO_ZONE_BLACK = frozenset(range(0, 4))
PROMO_ZONE_WHITE = frozenset(range(32, 36))


def _parse_setup_rank(rank_str):
    return [None if tok == "." else tok for tok in rank_str.split()]


def _file_char(c):
    # 0->a ... 25->z, 26->A ... 35->J
    if c < 26:
        return chr(ord('a') + c)
    return chr(ord('A') + c - 26)


def _usisq(row, col):
    return _file_char(col) + str(row + 1)


def parse_usimove(text, color):
    """'r33r2+' -> ((fr,fc),(tr,tc),promote). USI: file letter, rank number."""
    text = text.strip()
    promote = text.endswith('+')
    if promote:
        text = text[:-1]
    if len(text) < 4:
        return None
    def fc(ch):
        if 'a' <= ch <= 'z':
            return ord(ch) - ord('a')
        if 'A' <= ch <= 'J':
            return 26 + ord(ch) - ord('A')
        return None
    f1, r1, f2, r2 = text[0], text[1], text[2], text[3]
    c1 = fc(f1)
    c2 = fc(f2)
    try:
        r1v = int(r1)
        r2v = int(r2)
    except ValueError:
        return None
    if c1 is None or c2 is None:
        return None
    return ((r1v - 1, c1), (r2v - 1, c2), promote)


class Board:
    """Lightweight Taikyoku shogi board. Cells: (abbrev, color) or None."""
    def __init__(self):
        self.cells: list[list[tuple[str, int] | None]] = [[None] * N for _ in range(N)]
        self.side = BLACK
        self.ply = 0
        self.no_progress = 0
        self.history = []
        self.rep_hist = []
        self.rep_counts = {}
        self.setup_initial()

    def clone(self):
        b = Board.__new__(Board)
        b.cells = [row[:] for row in self.cells]
        b.side = self.side
        b.ply = self.ply
        b.no_progress = self.no_progress
        b.history = list(self.history)
        b.rep_hist = list(self.rep_hist)
        b.rep_counts = dict(self.rep_counts)
        return b

    def setup_initial(self):
        self.cells = [[None] * N for _ in range(N)]
        self.side = BLACK
        self.ply = 0
        self.no_progress = 0
        self.history = []
        self.rep_hist = []
        self.rep_counts = {}
        for ri, rank in enumerate(SETUP_RANKS):
            row = 35 - ri
            for ci, pt in enumerate(_parse_setup_rank(rank)):
                if pt is not None:
                    self.cells[row][ci] = (pt, BLACK)
        for ri, rank in enumerate(SETUP_RANKS):
            row = ri
            toks = _parse_setup_rank(rank)
            for ci, pt in enumerate(toks):
                if pt is not None:
                    self.cells[row][N - 1 - ci] = (pt, WHITE)
        self.record_repetition()

    def record_repetition(self):
        h = self._hash()
        self.rep_hist.append(h)
        self.rep_counts[h] = self.rep_counts.get(h, 0) + 1

    def _hash(self):
        h = 0
        for r in range(N):
            for c in range(N):
                cell = self.cells[r][c]
                if cell:
                    h ^= (hash((cell[0], cell[1], r, c)) & 0xFFFFFFFF)
        h ^= self.side
        return h

    def in_promo_zone(self, row, color):
        return row in PROMO_ZONE_BLACK if color == BLACK else row in PROMO_ZONE_WHITE

    def can_promote(self, abbrev):
        return PIECE_DATA[abbrev][3] is not None

    def promotes_to(self, abbrev):
        return PIECE_DATA[abbrev][3]

    def is_royal(self, abbrev):
        return PIECE_DATA[abbrev][2]

    def legal_moves(self):
        color = self.side
        moves = []
        for r in range(N):
            for c in range(N):
                cell = self.cells[r][c]
                if not cell or cell[1] != color:
                    continue
                abbrev = cell[0]
                betza = PIECE_DATA[abbrev][0]
                for (dr, dc, slide, maxrng) in betza_moves(betza, color):
                    steps = range(1, (maxrng or N) + 1) if slide else range(1, 2)
                    for s in steps:
                        tr, tc = r + dr * s, c + dc * s
                        if not (0 <= tr < N and 0 <= tc < N):
                            break
                        target = self.cells[tr][tc]
                        if target is None:
                            moves.append(self._make(r, c, tr, tc, abbrev, color, None, None))
                            continue
                        if target[1] != color:
                            moves.append(self._make(r, c, tr, tc, abbrev, color, target[0], target[1]))
                        break
        return moves

    def _make(self, fr, fc, tr, tc, abbrev, color, cap_abbrev, cap_color):
        pt = abbrev
        promote = False
        promo_abbrev = abbrev
        if self.can_promote(pt) and self.in_promo_zone(tr, color):
            promote = True
            promo_abbrev = self.promotes_to(pt) or abbrev
        return {
            'from': (fr, fc), 'to': (tr, tc), 'abbrev': abbrev, 'color': color,
            'promote': promote, 'promo_abbrev': promo_abbrev,
            'cap': cap_abbrev, 'cap_color': cap_color,
        }

    def apply(self, mv):
        fr, fc = mv['from']
        tr, tc = mv['to']
        cap_cell = self.cells[tr][tc]
        is_cap = cap_cell is not None or mv['promote']
        self.no_progress = 0 if (is_cap or mv['promote']) else self.no_progress + 1
        undo = {'cells_before': [row[:] for row in self.cells], 'side': self.side,
                'no_progress': self.no_progress}
        self.cells[fr][fc] = None
        self.cells[tr][tc] = (mv['promo_abbrev'], mv['color'])
        self.side = WHITE if self.side == BLACK else BLACK
        self.ply += 1
        self.history.append(undo)
        self.record_repetition()
        return undo

    def undo(self, undo):
        self.cells = [row[:] for row in undo['cells_before']]
        self.side = undo['side']
        self.no_progress = undo['no_progress']
        self.history.pop()
        self.rep_hist.pop()
        self.rep_counts = {}
        for h in self.rep_hist:
            self.rep_counts[h] = self.rep_counts.get(h, 0) + 1

    def game_result(self):
        b_royal = w_royal = False
        for r in range(N):
            for c in range(N):
                cell = self.cells[r][c]
                if cell and self.is_royal(cell[0]):
                    if cell[1] == BLACK:
                        b_royal = True
                    else:
                        w_royal = True
        if b_royal and w_royal:
            if self.no_progress >= 1000 or self.rep_counts.get(self._hash(), 0) >= 3:
                return 'draw'
            return None
        if b_royal and not w_royal:
            return 'black'
        if not b_royal and w_royal:
            return 'white'
        return 'draw'



class UsiEngine:
    def __init__(self, path, net_path=None):
        self.path = str(path)
        self.net_path = str(Path(net_path).resolve()) if net_path else None
        self.proc: subprocess.Popen[str] | None = None
        self.queue: queue.Queue[str | None] | None = None
        self.thread: threading.Thread | None = None

    def start(self):
        env = None
        if self.net_path:
            env = os.environ.copy()
            env["TAIKYOKU_NET"] = self.net_path
        self.proc = subprocess.Popen([self.path], stdin=subprocess.PIPE,
                                     stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                     text=True, bufsize=1, env=env)
        self.queue = queue.Queue()
        self.thread = threading.Thread(target=self._reader, daemon=True)
        self.thread.start()

    def _reader(self):
        proc = self.proc
        q = self.queue
        if proc is None or q is None:
            return
        stdout = proc.stdout
        if stdout is None:
            return
        try:
            for line in stdout:
                q.put(line.rstrip("\n"))
        except Exception:
            pass
        q.put(None)

    def _readline(self, timeout):
        q = self.queue
        if q is None:
            return None
        try:
            return q.get(timeout=timeout)
        except queue.Empty:
            return None

    def _send(self, s):
        proc = self.proc
        if proc is None or proc.stdin is None:
            return
        proc.stdin.write(s + "\n")
        proc.stdin.flush()

    def _expect(self, token, timeout=10.0):
        deadline = time.monotonic() + timeout
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise RuntimeError("usi timeout waiting " + token)
            line = self._readline(remaining)
            if line is None:
                raise RuntimeError("usi timeout waiting " + token)
            if line.startswith(token):
                return

    def usi(self):
        self._send("usi")
        self._expect("usiok")
        self._send("isready")
        self._expect("readyok")

    def go(self, depth, timeout=60.0):
        self._send("position startpos")
        self._send(f"go depth {depth}")
        best = None
        deadline = time.monotonic() + timeout
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                break
            line = self._readline(remaining)
            if line is None:
                break
            if line.startswith("bestmove "):
                best = line.split(None, 1)[1].split()[0]
                break
        return best

    def close(self):
        try:
            self._send("quit")
        except Exception:
            pass
        if self.proc is not None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.proc.kill()


def play_game(cand_path, base_path, depth, cand_net=None, base_net=None, plies_cap=500):
    """Play one game; candidate starts as black. Returns 'black'/'white'/'draw'."""
    ea = UsiEngine(cand_path, cand_net)
    eb = UsiEngine(base_path, base_net)
    ea.start()
    eb.start()
    ea.usi()
    eb.usi()
    board = Board()
    result = 'draw'
    usi_moves = []  # usi move strings played so far
    try:
        for _ply in range(plies_cap):
            engine = ea if board.side == BLACK else eb
            # the side to move is `board.side`; both engines search from startpos with the
            # full move history so they see the same position.
            engine._send("position startpos moves " + " ".join(usi_moves))
            engine._send(f"go depth {depth}")
            best = None
            deadline = time.monotonic() + 60.0
            while True:
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    break
                line = engine._readline(remaining)
                if line is None:
                    break
                if line.startswith("bestmove "):
                    best = line.split(None, 1)[1].split()[0]
                    break
            if best is None or best == "resign":
                # side to move could not move / resigned -> loses
                result = 'white' if board.side == BLACK else 'black'
                break
            mv = parse_usimove(best, board.side)
            if mv is None:
                result = 'white' if board.side == BLACK else 'black'
                break
            (fr, fc), (tr, tc), promote = mv
            # find matching legal move
            chosen = None
            for lm in board.legal_moves():
                if lm['from'] == (fr, fc) and lm['to'] == (tr, tc):
                    if promote or not lm['promote']:
                        chosen = lm
                        break
            if chosen is None:
                result = 'white' if board.side == BLACK else 'black'
                break
            board.apply(chosen)
            usi_moves.append(_usisq(*chosen['from']) + _usisq(*chosen['to']) + ('+' if chosen['promote'] else ''))
            res = board.game_result()
            if res is not None:
                result = res
                break
    finally:
        ea.close()
        eb.close()
    return result


def evaluate_strength(candidate, baseline, val_games, depth=3, candidate_net=None,
                      baseline_net=None, max_plies=500):
    """Real head-to-head evaluation: candidate vs baseline, returns Elo gain."""
    cand_wins = draws = base_wins = 0
    for g in range(val_games):
        # alternate colors
        if g % 2 == 0:
            res = play_game(candidate, baseline, depth, candidate_net, baseline_net,
                            max_plies)  # candidate = black
            if res == 'black':
                cand_wins += 1
            elif res == 'white':
                base_wins += 1
            else:
                draws += 1
        else:
            res = play_game(baseline, candidate, depth, baseline_net, candidate_net,
                            max_plies)  # candidate = white
            if res == 'white':
                cand_wins += 1
            elif res == 'black':
                base_wins += 1
            else:
                draws += 1
    total = cand_wins + draws + base_wins
    if total == 0:
        return 0.0
    score = (cand_wins + 0.5 * draws) / total
    # Elo gain approximation (400 * log10 odds), clamped
    if score <= 0:
        return -600.0
    if score >= 1:
        return 600.0
    return 400.0 * math.log10(score / (1.0 - score))


def main():
    ap = argparse.ArgumentParser(description="Admission gate for exported NNUE networks.")
    ap.add_argument("--candidate", required=True, help="candidate USI engine executable")
    ap.add_argument("--baseline", required=True, help="baseline USI engine executable")
    ap.add_argument("--candidate-net", help="candidate .tkn/.tkn.zst loaded via TAIKYOKU_NET")
    ap.add_argument("--baseline-net", help="baseline .tkn/.tkn.zst loaded via TAIKYOKU_NET")
    ap.add_argument("--min-elo", type=float, default=0.0,
                    help="minimum Elo gain required (default 0)")
    ap.add_argument("--val-games", type=int, default=10,
                    help="validation games (default 10)")
    ap.add_argument("--depth", type=int, default=3, help="search depth (default 3)")
    ap.add_argument("--max-plies", type=int, default=500,
                    help="maximum plies per validation game (default 500)")
    args = ap.parse_args()

    if bool(args.candidate_net) != bool(args.baseline_net):
        ap.error("--candidate-net and --baseline-net must be supplied together")
    if args.val_games < 1 or args.depth < 1 or args.max_plies < 1:
        ap.error("--val-games, --depth and --max-plies must be positive")
    if not Path(args.candidate).exists():
        print(f"✗ candidate engine not found: {args.candidate}", file=sys.stderr)
        sys.exit(1)
    if not Path(args.baseline).exists():
        print(f"✗ baseline engine not found: {args.baseline}", file=sys.stderr)
        sys.exit(1)
    for label, net_path in (("candidate", args.candidate_net), ("baseline", args.baseline_net)):
        if net_path:
            if not net_path.endswith((".tkn", ".tkn.zst")):
                ap.error(f"{label} network must be an exported .tkn/.tkn.zst file; "
                         "export .pt checkpoints with training/export_checkpoint.py")
            if not Path(net_path).is_file():
                print(f"✗ {label} network not found: {net_path}", file=sys.stderr)
                sys.exit(1)

    elo_gain = evaluate_strength(
        args.candidate, args.baseline, args.val_games, args.depth,
        args.candidate_net, args.baseline_net, args.max_plies,
    )
    print(f"candidate engine: {args.candidate}")
    print(f"baseline engine:  {args.baseline}")
    if args.candidate_net:
        print(f"candidate network: {args.candidate_net}")
        print(f"baseline network:  {args.baseline_net}")
    print(f"estimated Elo gain: {elo_gain:+.1f} over {args.val_games} games "
          f"(depth {args.depth}, max {args.max_plies} plies)")

    if elo_gain >= args.min_elo:
        print("✓ ADMISSION: PASS")
        sys.exit(0)
    else:
        print(f"✗ ADMISSION: FAIL (gain {elo_gain:+.1f} < required {args.min_elo:+.1f})")
        sys.exit(1)


if __name__ == "__main__":
    main()
