#!/usr/bin/env python3
"""Draws the blueprints of the locked cases: docs/cases/*.svg, and with --png (needs Google Chrome) assets/ui/case-*.png."""
import os, pathlib, random, subprocess, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
W, H = 640, 420
GOOSE = '''<g transform="translate({x} {y}) scale({s})">
  <path class="solid" d="M-34 8Q-40 -14 -14 -17Q2 -19 7 -33Q6 -60 22 -62Q37 -62 37 -47Q37 -40 32 -33Q31 -20 37 -6Q40 22 6 25Q-24 26 -34 8Z"/>
  <path class="gold" d="M36 -52L55 -45L36 -40Z"/><circle class="dot" cx="27" cy="-50" r="3"/>
  <path class="line" d="M-20 0Q-6 -8 8 0Q4 14 -10 13M-5 25V36H2M11 25V36H18"/>
  <path class="gold" d="M8 -29Q20 -21 33 -27L32 -19Q20 -14 7 -21Z"/>
</g>'''
def goose(x, y, s=1.0): return GOOSE.format(x=x, y=y, s=s)
def gear(x, y, r, n=10, cls="solid"):
    from math import cos, sin, tau
    pts = []
    for i in range(n):
        for d, k in ((-.30, .8), (-.18, 1), (.18, 1), (.30, .8)):
            a = (i + d) * tau / n
            pts.append(f"{x + cos(a) * r * k:.1f} {y + sin(a) * r * k:.1f}")
    return f'<path class="{cls}" d="M{"L".join(pts)}Z"/><circle class="line" cx="{x}" cy="{y}" r="{r * .32:.1f}"/>'
def stars(seed, n, top=170):
    r = random.Random(seed)
    return "".join(f'<circle class="dot" cx="{r.randint(24, W - 24)}" cy="{r.randint(20, top)}" r="{r.choice([1.6, 2.2, 3])}"/>' for _ in range(n))
def size(x1, x2, y, t):
    return f'<g class="dim"><path d="M{x1} {y}H{x2}M{x1} {y - 8}V{y + 8}M{x2} {y - 8}V{y + 8}"/></g><text x="{(x1 + x2) / 2}" y="{y - 7}">{t}</text>'

def sleeper():
    s = stars(3, 34, 130) + '<path class="solid" d="M525 78A34 34 0 1 1 497 26A27 27 0 0 0 525 78Z"/>'
    s += '<path class="faint" d="M0 262L95 170L160 226L250 138L345 236L430 160L520 244L590 196L640 240V330H0Z"/>'
    s += '<path class="line" d="M0 340H640M0 352H640"/>' + "".join(f'<path class="thin" d="M{x} 340L{x - 8} 358"/>' for x in range(14, 650, 26))
    # two carriages and an engine
    for x, w in ((18, 178), (208, 178)):
        s += f'<rect class="solid" x="{x}" y="222" width="{w}" height="92" rx="15"/><path class="line" d="M{x + 5} 238H{x + w - 5}M{x} 290H{x + w}"/>'
        for i in range(4): s += f'<rect class="{"gold" if (x, i) in ((18, 1), (208, 2)) else "line"}" x="{x + 16 + i * 39}" y="248" width="28" height="29" rx="6"/>'
        for d in (34, 64, w - 64, w - 34): s += f'<circle class="solid" cx="{x + d}" cy="326" r="13"/><circle class="dot" cx="{x + d}" cy="326" r="3"/>'
    s += '<path class="line" d="M196 304H208M386 304H398"/>'
    s += '<path class="solid" d="M398 314V204H470V236H578Q602 240 602 274V314Z"/><path class="line" d="M388 204H480M414 222H454V256H414Z M500 236V314M536 236V314"/>'
    s += '<path class="solid" d="M552 236V196H544L540 182H584L580 196H572V236Z"/><path class="solid" d="M602 292L628 330H590Z"/><circle class="gold" cx="600" cy="262" r="10"/>'
    for x, r in ((430, 24), (488, 24), (552, 16), (588, 16)): s += f'<circle class="solid" cx="{x}" cy="{338 - r}" r="{r}"/><circle class="line" cx="{x}" cy="{338 - r}" r="{r * .35:.0f}"/>'
    s += '<path class="line" d="M430 314H488"/><path class="faint" d="M548 172Q528 156 540 138Q520 112 488 126Q470 100 438 118Q404 112 402 138Q430 156 470 148Q500 170 548 172Z"/>'
    return s + goose(106, 186, .95) + size(18, 386, 388, "TWO CARRIAGES, ANY ORDER")

def gull_rock():
    s = stars(8, 20, 110)
    s += '<path class="beam" d="M322 100L18 40V148Z"/><path class="beam" d="M340 100L640 34V160Z"/>'
    s += '<path class="faint" d="M150 340Q180 268 250 274Q290 240 356 258Q430 250 462 296Q506 300 520 340Z"/>'
    s += '<path class="solid" d="M286 262L300 138H362L376 262Q330 276 286 262Z"/><path class="line" d="M297 170Q331 180 365 170M292 212Q331 224 370 212"/>'
    s += '<path class="solid" d="M288 138H374V126H288Z"/><rect class="gold" x="306" y="82" width="50" height="44" rx="4"/><path class="line" d="M322 82V126M340 82V126"/><path class="solid" d="M298 82Q331 40 364 82Z"/><path class="line" d="M331 60V38"/>'
    s += '<path class="solid" d="M318 264V238Q331 222 344 238V266Z"/><rect class="line" x="323" y="186" width="16" height="18" rx="7"/>'
    s += '<path class="solid" d="M410 270V232L440 208L470 232V278Z"/><path class="line" d="M402 238L440 208L478 238M430 274V250H450V276"/>'
    for y, a in ((334, 13), (360, 11), (386, 9)):
        s += f'<path class="line" d="M0 {y}' + "".join(f'q20 {-a} 40 0t40 0' for _ in range(8)) + '"/>'
    for x, y in ((96, 196), (148, 226), (520, 200), (560, 232), (92, 260)): s += f'<path class="line" d="M{x - 18} {y - 6}Q{x - 8} {y - 14} {x} {y}Q{x + 8} {y - 14} {x + 18} {y - 6}"/>'
    s += '<path class="solid" d="M70 326H168L152 352H88Z"/><path class="line" d="M118 326V272L156 314H118"/>'
    s += '<g class="dim"><path d="M566 268V350M558 268H574M558 350H574"/></g><text x="560" y="262">LOW TIDE</text>'
    return s + goose(228, 246, .8)

def pigeon():
    s = stars(5, 22, 90) + '<path class="faint" d="M0 372V262H70V214H128V372M640 372V240H586V196H520V372"/>'
    s += '<rect class="solid" x="168" y="118" width="304" height="254" rx="8"/><path class="solid" d="M156 118H484V100H156Z"/><path class="line" d="M168 172H472M168 226H472M168 280H472"/>'
    lit = {(0, 1), (1, 4), (2, 0)}
    for r in range(3):
        for c in range(6):
            if c in (2, 3): continue
            x = 184 + c * 48; y = 128 + r * 54
            s += f'<path class="{"gold" if (r, c) in lit else "line"}" d="M{x} {y + 36}V{y + 12}Q{x + 16} {y - 6} {x + 32} {y + 12}V{y + 36}Z"/>'
    s += '<rect class="solid" x="284" y="124" width="72" height="248" rx="4"/><path class="line" d="M320 124V196M296 196H344V252H296ZM320 196V252M320 252V372"/><path class="gold" d="M308 230V218H314L320 210L326 218H332V230Z"/>'
    s += '<path class="solid" d="M206 100V58H434V100Z"/><text class="sign" x="320" y="88">GRAND PIGEON</text>'
    s += '<path class="line" d="M184 372V312Q208 292 232 312V372M408 372V312Q432 292 456 312V372M140 372H500"/>'
    for x, y, f in ((226, 50, 1), (398, 50, -1), (462, 92, -1), (90, 206, 1), (556, 188, -1)):
        s += f'<g transform="translate({x} {y}) scale({f} 1)"><path class="solid" d="M-22 6Q-14 -8 2 -8Q4 -20 14 -19Q22 -18 21 -9L28 -6L20 -3Q20 8 4 8L-6 8Z"/><circle class="dot" cx="14" cy="-11" r="1.8"/></g>'
    return s + goose(534, 336, .95) + size(168, 472, 402, "ONE LIFT, SEVENTY YEARS")

def carousel():
    s = stars(11, 26, 120)
    s += '<path class="faint" d="M0 330H640V344H0ZM36 344V420M116 344V420M196 344V420M444 344V420M524 344V420M604 344V420"/>'
    s += '<path class="solid" d="M150 152Q320 20 490 152Z"/><path class="line" d="M320 58Q250 90 226 150M320 58Q390 90 414 150M320 58V152"/><path class="gold" d="M320 58V28L350 38L320 48"/>'
    s += '<path class="solid" d="M150 152H490V170H150Z"/><path class="solid" d="' + "".join(f"M{150 + i * 42.5:.1f} 170q21.2 30 42.5 0" for i in range(8)) + '"/>'
    s += '<path class="solid" d="M292 180H348V304H292Z"/><path class="line" d="M302 192H338V288H302ZM302 240L338 196M302 266L338 222"/>'
    s += '<path class="solid" d="M136 304H504V318H136Z"/><path class="solid" d="M120 318H520V332H120Z"/>'
    for x, y, f in ((222, 252, 1), (418, 240, 1)):
        s += f'<path class="line" d="M{x} 178V304"/><g transform="translate({x} {y}) scale({f} 1)"><path class="solid" d="M-36 -8Q-38 -22 -24 -20Q0 -10 14 -20Q16 -44 34 -46L36 -54L42 -44Q54 -34 56 -22L46 -18L36 -26Q32 -8 28 4L36 24L26 26L16 10H-14L-20 28L-30 26L-26 6Q-34 2 -36 -8Z"/><path class="line" d="M-36 -10Q-52 -6 -48 14"/><path class="gold" d="M-10 -14Q0 -24 10 -16V-4H-10Z"/><circle class="dot" cx="40" cy="-34" r="2.4"/></g>'
    s += '<path class="line" d="M556 330V214M530 330L556 214L582 330"/>' + '<circle class="solid" cx="556" cy="206" r="54"/>' + "".join(f'<path class="thin" transform="rotate({a} 556 206)" d="M556 206V152"/><rect class="{"gold" if a == 45 else "solid"}" transform="rotate({a} 556 206) rotate({-a} 556 152)" x="547" y="145" width="18" height="14" rx="5"/>' for a in range(0, 360, 45))
    return s + goose(76, 300, 1.0) + size(136, 504, 380, "EVERY MIRROR IS A WINDOW")

def marmalade():
    s = stars(21, 60, 250) + '<circle class="faint" cx="96" cy="86" r="48"/><path class="thin" d="M58 66Q80 82 72 104Q92 118 108 104Q126 110 132 96M92 40Q104 60 128 58"/>'
    s += '<path class="faint" d="M0 326Q110 292 220 322Q340 352 460 316Q560 296 640 324V420H0Z"/>'
    for x, y, r in ((96, 372, 30), (172, 398, 20), (556, 382, 34), (446, 356, 13)): s += f'<ellipse class="line" cx="{x}" cy="{y}" rx="{r}" ry="{r * .3:.0f}"/>'
    s += '<path class="solid" d="M196 322V268A96 96 0 0 1 388 268V322Z"/><path class="line" d="M196 268H388M292 172V322M228 200Q248 240 246 322M356 200Q336 240 338 322"/>'
    s += '<path class="gold" d="M262 322V296H270V288H314V296H322V322Z"/><path class="line" d="M270 304H314"/>'
    s += '<path class="solid" d="M388 322V286H440V322Z"/><path class="solid" d="M440 322V252Q476 228 512 252V322Z"/><path class="line" d="M460 322V274Q476 262 492 274V322M400 286V322M414 286V322M428 286V322"/>'
    s += '<path class="line" d="M476 236V206"/><path class="solid" d="M448 172Q452 212 498 204Z"/><path class="line" d="M472 190L492 166"/><circle class="gold" cx="494" cy="163" r="5"/>'
    s += '<path class="solid" d="M556 316V196Q556 158 580 132Q604 158 604 196V316Z"/><path class="solid" d="M556 270L534 316H556ZM604 270L626 316H604Z"/><circle class="line" cx="580" cy="204" r="13"/><path class="line" d="M556 176H604M556 288H604"/>'
    s += goose(118, 318, 1.05) + '<circle class="glass" cx="146" cy="270" r="30"/><path class="line" d="M60 338V262M60 264H26V286H60"/>'
    return s + size(196, 388, 402, "BREAKFAST DOME")

SCENES = {"sleeper": sleeper, "gull-rock": gull_rock, "pigeon": pigeon, "carousel": carousel, "marmalade": marmalade}
STYLE = '''<style>
  path,circle,rect,ellipse{stroke-linejoin:round;stroke-linecap:round}
  .solid{fill:#2a679f;stroke:#f2f9ff;stroke-width:3.6} .line{fill:none;stroke:#f2f9ff;stroke-width:3}
  .thin{fill:none;stroke:#bfe0f8;stroke-width:2} .faint{fill:#23598f;stroke:#8dbfe6;stroke-width:2.4}
  .gold{fill:#ffca57;stroke:#f2f9ff;stroke-width:3} .dot{fill:#f2f9ff} .beam{fill:#ffe39a;opacity:.2}
  .glass{fill:#cfeaff;fill-opacity:.22;stroke:#f2f9ff;stroke-width:3} .dim path{fill:none;stroke:#ffdf94;stroke-width:2.4}
  text{fill:#ffdf94;font:800 15px Nunito,sans-serif;letter-spacing:1.5px;text-anchor:middle} text.sign{fill:#fff;letter-spacing:0;font:400 23px Caprasimo,Georgia,serif}
</style>'''
def svg(body):
    grid = "".join(f'<path d="M{x} 0V{H}"/>' for x in range(20, W, 20)) + "".join(f'<path d="M0 {y}H{W}"/>' for y in range(20, H, 20))
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}">{STYLE}<rect width="{W}" height="{H}" fill="#1c4d84"/><g stroke="#fff" stroke-opacity=".075" fill="none">{grid}</g>{body}</svg>\n'

def main():
    for name, scene in SCENES.items(): (HERE / f"{name}.svg").write_text(svg(scene()))
    if "--png" not in sys.argv: return
    root = HERE.parent.parent
    chrome = os.environ.get("CHROME", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
    fonts = "".join(f"@font-face{{font-family:{n};src:url({(root / 'assets/fonts' / f).as_uri()})}}" for n, f in (("Nunito", "nunito.ttf"), ("Caprasimo", "caprasimo.ttf")))
    for name in SCENES:
        with tempfile.TemporaryDirectory() as tmp:
            page = pathlib.Path(tmp) / "page.html"
            page.write_text(f"<style>{fonts}body{{margin:0;overflow:hidden}}svg{{display:block}}</style>" + (HERE / f"{name}.svg").read_text())
            subprocess.run([chrome, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--allow-file-access-from-files", f"--user-data-dir={tmp}/profile",
                f"--window-size={W},{H}", f"--screenshot={root / 'assets/ui' / f'case-{name}.png'}", page.as_uri()], check=True, stderr=subprocess.DEVNULL, timeout=60)
main()
