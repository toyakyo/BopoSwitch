"""BopoSwitch 圖示產生器：幾何繪製「A」與「中」，每個尺寸各自對齊像素。
用法：python3 tools/make_icon.py res [預覽資料夾]
只在給了預覽資料夾時才輸出 preview.png 與 256 像素 PNG。
"""
import sys, os
from PIL import Image, ImageDraw

SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
SS = 8  # 超取樣倍數

def palette(paused):
    if paused:
        return dict(tile=(250, 250, 250, 255), border=(200, 200, 200, 255),
                    a=(196, 196, 196, 255), zh=(170, 170, 170, 255))
    return dict(tile=(255, 255, 255, 255), border=(176, 176, 176, 255),
                a=(138, 138, 138, 255), zh=(20, 20, 20, 255))

def render(s, paused=False):
    c = palette(paused)
    big = Image.new("RGBA", (s * SS, s * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(big)
    P = lambda v: v * SS  # 像素 → 超取樣座標

    # 圓角白底，1px 灰框（大尺寸框線略粗）
    r = max(2, round(s * 0.21))
    bw = 1 if s <= 40 else round(s / 40)
    d.rounded_rectangle([0, 0, P(s) - 1, P(s) - 1], radius=P(r), fill=c["border"])
    d.rounded_rectangle([P(bw), P(bw), P(s - bw) - 1, P(s - bw) - 1],
                        radius=P(max(1, r - bw)), fill=c["tile"])

    # ── 「中」：右下，筆畫對齊整數像素 ──
    t = 1 if s <= 24 else round(s * 0.066)           # 筆畫粗細
    gx0, gx1 = round(s * 0.44), round(s * 0.87)
    gy0, gy1 = round(s * 0.34), round(s * 0.88)
    w = gx1 - gx0
    if (w - t) % 2:                           # 讓中豎剛好置中
        gx1 += 1; w += 1
    by0 = gy0 + round((gy1 - gy0) * 0.16)
    by1 = gy0 + round((gy1 - gy0) * 0.76)
    zh = c["zh"]
    rect = lambda x0, y0, x1, y1: d.rectangle([P(x0), P(y0), P(x1) - 1, P(y1) - 1], fill=zh)
    rect(gx0, by0, gx1, by0 + t)              # 口 上
    rect(gx0, by1 - t, gx1, by1)              # 口 下
    rect(gx0, by0, gx0 + t, by1)              # 口 左
    rect(gx1 - t, by0, gx1, by1)              # 口 右
    vx = gx0 + (w - t) // 2
    rect(vx, gy0, vx + t, gy1)                # 中豎

    # ── 「A」：左上，斜筆反鋸齒 ──
    ta = max(1.0, s * 0.068)
    ax0, ax1 = s * 0.13, s * 0.44
    ay0, ay1 = s * 0.12, s * 0.50
    if s <= 24:                               # 小尺寸對齊像素
        ax0, ax1, ay0, ay1 = round(ax0), round(ax1), round(ay0), round(ay1)
    apx = (ax0 + ax1) / 2
    a = c["a"]
    def stroke(x0, y0, x1, y1, width):
        d.line([(P(x0), P(y0)), (P(x1), P(y1))], fill=a, width=max(1, round(P(width))))
    stroke(apx, ay0, ax0 + ta / 2, ay1, ta)
    stroke(apx, ay0, ax1 - ta / 2, ay1, ta)
    d.polygon([(P(apx - ta * 0.55), P(ay0)), (P(apx + ta * 0.55), P(ay0)),
               (P(apx), P(ay0 + ta * 0.2))], fill=a)  # 尖頂補平
    cy = ay0 + (ay1 - ay0) * 0.66
    cx0 = ax0 + (apx - ax0) * 0.34 + ta * 0.2
    cx1 = ax1 - (ax1 - apx) * 0.34 - ta * 0.2
    hb = max(1, round(ta * 0.85))
    cyp = round(cy) if s <= 24 else cy
    d.rectangle([P(cx0), P(cyp), P(cx1), P(cyp + hb) - 1], fill=a)

    img = big.resize((s, s), Image.LANCZOS)
    return img

def main(out, preview=None):
    os.makedirs(out, exist_ok=True)
    for paused, name in [(False, "boposwitch"), (True, "boposwitch-paused")]:
        # 暫停版只給托盤用，16–48 就夠，檔案較小
        sizes = [s for s in SIZES if s <= 48] if paused else SIZES
        imgs = [render(s, paused) for s in sizes]
        imgs[-1].save(os.path.join(out, name + ".ico"),
                      sizes=[(s, s) for s in sizes], append_images=imgs[:-1])
        if preview:
            os.makedirs(preview, exist_ok=True)
            render(256, paused).save(os.path.join(preview, name + "-256.png"))
    if not preview:
        return
    # 預覽：亮底與暗底，各尺寸原寸，另附 4 倍放大
    sizes = [16, 20, 24, 32, 48, 64, 128]
    W = sum(sizes) + 20 * (len(sizes) + 1)
    rows = []
    for bg in [(243, 243, 243, 255), (32, 32, 32, 255)]:
        for paused in (False, True):
            row = Image.new("RGBA", (W, 148), bg)
            x = 20
            for s in sizes:
                im = render(s, paused)
                row.alpha_composite(im, (x, 74 - s // 2))
                x += s + 20
            rows.append(row)
    zoom = Image.new("RGBA", (W, 148), (243, 243, 243, 255))
    x = 20
    for s in (16, 20, 24, 32):
        im = render(s).resize((s * 4, s * 4), Image.NEAREST)
        zoom.alpha_composite(im, (x, 74 - s * 2))
        x += s * 4 + 20
    rows.append(zoom)
    sheet = Image.new("RGBA", (W, 148 * len(rows)))
    for i, r in enumerate(rows):
        sheet.alpha_composite(r, (0, i * 148))
    sheet.convert("RGB").save(os.path.join(preview, "preview.png"))

if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else None)
