"""Writes the files next to this one: Barlow, the interface's font, as TrueType, with the figures, comma, percent sign
and almost-equal sign of Inter, which are easier to tell apart small (docs/native-ui.md, 「小数字」); and as it is, for
the big figures.

  python make.py <barlow> <inter> [inter_var]
                                    <barlow>: the `files` folder of the npm package @fontsource/barlow@5.2.8
                                              (`npm pack @fontsource/barlow@5.2.8`, untar, then `package/files`)
                                    <inter>: the `extras/ttf` folder of Inter-4.1.zip (github.com/rsms/inter/releases)
                                    [inter_var]: optional path to `InterVariable.ttf` (or `Inter-4.1.zip`) to build
                                                 `inter-num-vf.ttf` for stepless roster digits

Needs fonttools with brotli, and ttfautohint-py."""
import io
import sys
import zipfile
from pathlib import Path

from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from ttfautohint import ttfautohint

FROM_INTER = "0123456789.,%≈+-–wk"
NUM_VF_CHARS = "0123456789.,%≈+-–—wk"
# Slightly condensed horizontally so Inter's bold digits match Barlow's compact rhythm.
X_SCALE = 0.93
COMPACT_ADV = {
    **{c: 580 for c in "0123456789+-≈"},
    ".": 220,
    ",": 220,
    "%": 840,
    "–": 490,
}
NUM_VF_COMPACT_ADV = {
    **COMPACT_ADV,
    "—": 950,
}


def shaped(font, glyph, *tags):
    """What the one-for-one substitutions of these OpenType features make of a glyph: in the font's order, not the tags'."""
    gsub = font["GSUB"].table
    for i in sorted({i for r in gsub.FeatureList.FeatureRecord if r.FeatureTag in tags for i in r.Feature.LookupListIndex}):
        for table in gsub.LookupList.Lookup[i].SubTable:
            to = getattr(getattr(table, "ExtSubTable", table), "mapping", {}).get(glyph)
            if to:
                glyph = to
                break
    return glyph


def graft(font, donor):
    scale = font["head"].unitsPerEm / donor["head"].unitsPerEm
    sx = scale * X_SCALE
    ours, theirs, glyphs = font.getBestCmap(), donor.getBestCmap(), donor.getGlyphSet()
    for char in FROM_INTER:
        # the kit asks for `tnum` in all text; ss01 is Inter's open figures
        source = shaped(donor, theirs[ord(char)], "tnum", "ss01")
        drawn = DecomposingRecordingPen(glyphs)
        glyphs[source].draw(drawn)
        name = ours.get(ord(char))
        if name is None:
            name = f"uni{ord(char):04X}"
            font.setGlyphOrder(font.getGlyphOrder() + [name])
            for table in font["cmap"].tables:
                table.cmap[ord(char)] = name
        for to in {name, shaped(font, name, "tnum")}:
            pen = TTGlyphPen(None)
            drawn.replay(TransformPen(pen, (sx, 0, 0, scale, 0, 0)))
            glyph = pen.glyph()
            glyph.recalcBounds(font["glyf"])
            if char in COMPACT_ADV:
                adv = COMPACT_ADV[char]
                dx = round((adv - (glyph.xMax - glyph.xMin)) / 2) - glyph.xMin
                pen2 = TTGlyphPen(None)
                drawn.replay(TransformPen(pen2, (sx, 0, 0, scale, dx, 0)))
                glyph = pen2.glyph()
                glyph.recalcBounds(font["glyf"])
            else:
                adv = round(donor["hmtx"][source][0] * sx)
            font["glyf"][to] = glyph
            font["hmtx"][to] = (adv, glyph.xMin)
    widths = {font["hmtx"][shaped(font, font.getBestCmap()[ord(d)], "tnum")][0] for d in "0123456789"}
    assert len(widths) == 1, f"the figures are not of one width: {widths}"


def hinted(font):
    """A glyph's hints call its own font's programs, so none can come along: they are made anew for the whole font."""
    for table in ("fpgm", "prep", "cvt ", "gasp"):
        if table in font:
            del font[table]
    for name in font.getGlyphOrder():
        font["glyf"][name].removeHinting()
    plain = io.BytesIO()
    font.save(plain)
    return ttfautohint(
        in_buffer=plain.getvalue(),
        no_info=True,
        gray_stem_width_mode=0,
        gdi_cleartype_stem_width_mode=0,
        dw_cleartype_stem_width_mode=0,
        windows_compatibility=True,
    )


def _load_inter_var(path: Path) -> TTFont:
    if path.suffix.lower() == ".zip":
        with zipfile.ZipFile(path) as zf:
            return TTFont(io.BytesIO(zf.read("InterVariable.ttf")), recalcTimestamp=False)
    return TTFont(path, recalcTimestamp=False)


def _unwrap_single_composite(font: TTFont, glyph_name: str) -> str:
    """Follows a 1-component wrapper composite (such as `two.tf` -> `two`) at zero offset."""
    glyf = font["glyf"]
    while glyf[glyph_name].isComposite() and len(glyf[glyph_name].components) == 1:
        comp = glyf[glyph_name].components[0]
        if comp.x != 0 or comp.y != 0 or comp.flags & 0x00C8:  # scale/2x2 transform flags
            break
        glyph_name = comp.glyphName
    return glyph_name


def _scale_glyph_and_gvar(font: TTFont, glyph_name: str, sx: float, target_adv: int | None):
    """Horizontally scales a glyph and its `gvar` deltas, optionally centering in a fixed advance width."""
    glyf = font["glyf"]
    g = glyf[glyph_name]
    gvar = font["gvar"].variations.get(glyph_name, [])

    if g.isComposite():
        n_pts = len(g.components)
        for comp in g.components:
            comp.x = round(comp.x * sx)
    else:
        n_pts = len(g.coordinates) if g.numberOfContours > 0 else 0
        if n_pts:
            g.coordinates.transform(((sx, 0), (0, 1)))
            g.coordinates.toInt()
    g.recalcBounds(glyf)

    if target_adv is not None:
        adv = target_adv
        dx = round((adv - (g.xMax - g.xMin)) / 2) - g.xMin if n_pts else 0
        if dx:
            if g.isComposite():
                for comp in g.components:
                    comp.x += dx
            else:
                g.coordinates.translate((dx, 0))
                g.coordinates.toInt()
            g.recalcBounds(glyf)
    else:
        adv = round(font["hmtx"][glyph_name][0] * sx)
        dx = 0

    orig_lsb = g.xMin if n_pts else 0
    font["hmtx"][glyph_name] = (adv, orig_lsb)

    for var in gvar:
        coords = list(var.coordinates)
        for i, pt in enumerate(coords):
            if pt is None:
                continue
            vx, vy = pt
            if i < n_pts:
                coords[i] = (round(vx * sx), vy)
            elif i == n_pts:
                # Keep left phantom point fixed when advance is fixed.
                coords[i] = (0, 0) if target_adv is not None else (round(vx * sx), vy)
            elif i == n_pts + 1:
                # Zero right phantom delta for fixed tabular advance across all weights.
                coords[i] = (0, 0) if target_adv is not None else (round(vx * sx), vy)
        var.coordinates = coords


def build_num_vf(inter_var_path: Path, out_path: Path):
    """Builds a compact single-axis (`wght`) variable font for stepless roster numbers."""
    raw = _load_inter_var(inter_var_path)
    vf = instantiateVariableFont(raw, {"opsz": 18}, inplace=False)
    for g in vf.getGlyphOrder():
        vf["gvar"].variations.setdefault(g, [])

    cmap = vf.getBestCmap()
    char_to_glyph = {}
    for ch in NUM_VF_CHARS:
        cp = ord(ch)
        orig = cmap[cp]
        mapped = _unwrap_single_composite(vf, shaped(vf, orig, "tnum", "ss01"))
        char_to_glyph[ch] = mapped
        for t in vf["cmap"].tables:
            if cp in t.cmap:
                t.cmap[cp] = mapped

    opts = Options()
    opts.layout_features = []
    opts.drop_tables += ["GSUB", "GPOS", "GDEF", "STAT", "HVAR"]
    opts.name_IDs = [1, 2, 3, 4, 6, 16, 17]
    opts.hinting = False
    subsetter = Subsetter(options=opts)
    subsetter.populate(text=NUM_VF_CHARS)
    subsetter.subset(vf)

    # Clear hinting programs that referenced dropped tables or original glyph indices.
    for table in ("fpgm", "prep", "cvt ", "gasp", "VVAR", "MVAR"):
        if table in vf:
            del vf[table]
    for g in vf.getGlyphOrder():
        if hasattr(vf["glyf"][g], "removeHinting"):
            vf["glyf"][g].removeHinting()

    # Read cmap AFTER subsetting, because fontTools.subset may rename glyphs (e.g. `period.tf` -> `period`).
    upm = vf["head"].unitsPerEm
    post_cmap = vf.getBestCmap()
    fixed_adv_by_glyph = {}
    for ch in NUM_VF_CHARS:
        if ch in NUM_VF_COMPACT_ADV:
            fixed_adv_by_glyph[post_cmap[ord(ch)]] = round(NUM_VF_COMPACT_ADV[ch] * upm / 1000)

    # Scale simple glyphs before composites so composite centering reads final child bounds.
    ordered = sorted(vf.getGlyphOrder(), key=lambda g: vf["glyf"][g].isComposite())
    scaled = set()
    for gname in ordered:
        if gname == ".notdef" or gname in scaled:
            continue
        _scale_glyph_and_gvar(vf, gname, X_SCALE, fixed_adv_by_glyph.get(gname))
        scaled.add(gname)

    # Ensure every fixed-advance glyph stays inside [0, adv] at the boldest weight (e.g. `%` widens rightwards in Inter).
    bold_snap = io.BytesIO()
    vf.save(bold_snap)
    bold_inst = instantiateVariableFont(TTFont(io.BytesIO(bold_snap.getvalue())), {"wght": 900}, inplace=False)
    bold_cmap = bold_inst.getBestCmap()
    for ch in NUM_VF_CHARS:
        if ch not in NUM_VF_COMPACT_ADV:
            continue
        gname = post_cmap[ord(ch)]
        adv = fixed_adv_by_glyph[gname]
        bg = bold_inst["glyf"][bold_cmap[ord(ch)]]
        bg.recalcBounds(bold_inst["glyf"])
        shift = round((bg.xMin + bg.xMax - adv) / 2)
        if bg.xMin < 0 or bg.xMax > adv:
            for var in vf["gvar"].variations.get(gname, []):
                if var.axes.get("wght") == (0.0, 1.0, 1.0):
                    coords = list(var.coordinates)
                    n_pts = len(vf["glyf"][gname].components) if vf["glyf"][gname].isComposite() else len(vf["glyf"][gname].coordinates)
                    # Translate point deltas directly so the outline stays centered inside `[0, adv]` in all renderers.
                    for i in range(n_pts):
                        if coords[i] is not None:
                            vx, vy = coords[i]
                            coords[i] = (vx - shift, vy)
                    coords[n_pts] = (0, 0)
                    coords[n_pts + 1] = (0, 0)
                    var.coordinates = coords

    # Align vertical metrics to Barlow (UPM 1000 -> UPM 2048).
    vf["hhea"].ascent = round(1000 * upm / 1000)
    vf["hhea"].descent = round(-200 * upm / 1000)
    vf["hhea"].lineGap = 0
    os2 = vf["OS/2"]
    os2.sTypoAscender = vf["hhea"].ascent
    os2.sTypoDescender = vf["hhea"].descent
    os2.sTypoLineGap = 0
    os2.usWinAscent = round(1112 * upm / 1000)
    os2.usWinDescent = round(249 * upm / 1000)
    os2.fsSelection |= 1 << 7  # USE_TYPO_METRICS

    # Clear existing name records and write clean typographic + WWS names for DirectWrite.
    vf["name"].names = []
    for name_id, text in (
        (1, "Inter Num"),
        (2, "Regular"),
        (3, "InterNum-Regular"),
        (4, "Inter Num"),
        (6, "InterNum"),
        (16, "Inter Num"),
        (17, "Regular"),
    ):
        vf["name"].setName(text, name_id, 3, 1, 0x409)

    buf = io.BytesIO()
    vf.save(buf)
    data = buf.getvalue()
    out_path.write_bytes(data)

    # Self-verify: constant tabular digit advance and non-negative sidebearings across wght 400..800.
    expected_digit_adv = round(NUM_VF_COMPACT_ADV["0"] * upm / 1000)
    for wght in (400, 550, 700, 800):
        inst = instantiateVariableFont(TTFont(io.BytesIO(data)), {"wght": wght}, inplace=False)
        inst_cmap = inst.getBestCmap()
        digit_advs = {inst["hmtx"][inst_cmap[ord(d)]][0] for d in "0123456789"}
        assert digit_advs == {expected_digit_adv}, f"wght={wght}: expected {expected_digit_adv}, got {digit_advs}"
        for ch in NUM_VF_CHARS:
            gn = inst_cmap[ord(ch)]
            adv, _ = inst["hmtx"][gn]
            glyph = inst["glyf"][gn]
            glyph.recalcBounds(inst["glyf"])
            if ch in NUM_VF_COMPACT_ADV:
                assert glyph.xMin >= 0 and glyph.xMax <= adv, (
                    f"wght={wght} char={ch!r} ({gn}): bounds [{glyph.xMin}, {glyph.xMax}] outside [0, {adv}]"
                )
            else:
                assert glyph.xMin >= -20 and glyph.xMax <= adv + 20, (
                    f"wght={wght} char={ch!r} ({gn}): bounds [{glyph.xMin}, {glyph.xMax}] outside [-20, {adv + 20}]"
                )
    print(f"wrote {out_path.name}: {len(data)} bytes, {len(vf.getGlyphOrder())} glyphs, digit adv={expected_digit_adv} across wght 400..800")


if __name__ == "__main__":
    here, barlow, inter = Path(__file__).parent, Path(sys.argv[1]), Path(sys.argv[2])
    if len(sys.argv) <= 3 or sys.argv[3] != "--vf-only":
        for weight, style in ((500, "Medium"), (600, "SemiBold"), (700, "Bold")):
            font = TTFont(barlow / f"barlow-latin-{weight}-normal.woff2", recalcTimestamp=False)
            font.flavor = None
            # the web files call each weight a family of its own; DirectWrite is to find the weights under one name
            name = lambda family: [font["name"].setName(text, name_id, 3, 1, 0x409) for name_id, text in ((16, family), (17, style))]
            if weight in (600, 700):  # no big text is lighter or heavier
                name("Barlow Big")
                font.save(here / f"barlow-big-{weight}.ttf")
            name("Barlow")
            graft(font, TTFont(inter / f"Inter-{style}.ttf"))
            (here / f"barlow-{weight}.ttf").write_bytes(hinted(font))
    if len(sys.argv) >= 4:
        inter_var = Path(sys.argv[4]) if sys.argv[3] == "--vf-only" else Path(sys.argv[3])
        build_num_vf(inter_var, here / "inter-num-vf.ttf")
