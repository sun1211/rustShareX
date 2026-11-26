"""Generates the OCR sample images and their ground truth (RS6). Run: python3 gen_fixtures.py"""
import json
import random
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

OUT = Path(__file__).parent / "fixtures"
OUT.mkdir(exist_ok=True)
HELV = "/System/Library/Fonts/Helvetica.ttc"
MENLO = "/System/Library/Fonts/Menlo.ttc"
UNI = "/Library/Fonts/Arial Unicode.ttf"

EN = ["The quick brown fox jumps over the lazy dog.", "ShareX captures the screen, uploads it and copies the link.", "Settings > Hotkeys > Capture region: Ctrl+Shift+4"]
CODE = ["fn main() {", "    let url = \"https://example.com/a?b=1\";", "    println!(\"{}\", url.len());", "}"]

# name, lang (tesseract code), lines, font, size, fg, bg, noise
CASES = [
    ("en-body-24", "eng", EN, HELV, 24, (20, 20, 20), (255, 255, 255), 0),
    ("en-small-12", "eng", EN, HELV, 12, (20, 20, 20), (255, 255, 255), 0),
    ("en-dark-code-16", "eng", CODE, MENLO, 16, (220, 220, 220), (30, 30, 34), 0),
    ("en-lowcontrast-18", "eng", EN, HELV, 18, (150, 150, 150), (185, 185, 185), 0),
    ("en-noisy-20", "eng", EN, HELV, 20, (40, 40, 40), (235, 235, 235), 18),
    ("fr-accents-22", "fra", ["Élève à l'école: où êtes-vous allés ?", "Ça coûte 12,50 € après la remise."], UNI, 22, (0, 0, 0), (255, 255, 255), 0),
    ("ru-22", "rus", ["Съешь же ещё этих мягких французских булок", "Скриншот сохранён в папку Документы"], UNI, 22, (0, 0, 0), (255, 255, 255), 0),
    ("ja-24", "jpn", ["吾輩は猫である。名前はまだ無い。", "スクリーンショットを保存しました"], UNI, 24, (0, 0, 0), (255, 255, 255), 0),
    ("zh-cn-24", "chi_sim", ["今天天气很好，我们去公园玩。", "截图已保存到文档文件夹"], UNI, 24, (0, 0, 0), (255, 255, 255), 0),
    ("ko-24", "kor", ["다람쥐 헌 쳇바퀴에 타고파", "스크린샷이 저장되었습니다"], UNI, 24, (0, 0, 0), (255, 255, 255), 0),
    ("ar-26", "ara", ["لقد تم حفظ لقطة الشاشة في المجلد", "مرحبا بكم في البرنامج"], UNI, 26, (0, 0, 0), (255, 255, 255), 0),
    ("th-26", "tha", ["ภาพหน้าจอถูกบันทึกแล้ว", "ยินดีต้อนรับสู่โปรแกรม"], UNI, 26, (0, 0, 0), (255, 255, 255), 0),
    ("hi-26", "hin", ["स्क्रीनशॉट सहेजा गया है", "आपका स्वागत है"], UNI, 26, (0, 0, 0), (255, 255, 255), 0),
]

random.seed(7)
truth = {"ts-ocr-hello": {"lang": "eng", "text": "Hello ShareX\nOCR test 123"}}
for name, lang, lines, font_path, size, fg, bg, noise in CASES:
    font = ImageFont.truetype(font_path, size)
    pad = size
    line_h = int(size * 1.5)
    width = max(int(font.getlength(line)) for line in lines) + 2 * pad
    img = Image.new("RGB", (width, line_h * len(lines) + 2 * pad), bg)
    draw = ImageDraw.Draw(img)
    for i, line in enumerate(lines):
        draw.text((pad, pad + i * line_h), line, font=font, fill=fg)
    if noise:
        # Gaussian-like noise plus a slight blur, a stand-in for a compressed screenshot.
        px = img.load()
        for y in range(img.height):
            for x in range(img.width):
                r, g, b = px[x, y]
                d = int(random.gauss(0, noise))
                px[x, y] = (max(0, min(255, r + d)), max(0, min(255, g + d)), max(0, min(255, b + d)))
        img = img.filter(ImageFilter.GaussianBlur(0.6))
    img.save(OUT / f"{name}.png")
    truth[name] = {"lang": lang, "text": "\n".join(lines)}

(OUT / "truth.json").write_text(json.dumps(truth, ensure_ascii=False, indent=1), encoding="utf-8")

# A subject on a gradient: input of the background-removal timing (the output is checked for a foreground mask).
subject = Image.new("RGB", (1280, 720))
sd = ImageDraw.Draw(subject)
for y in range(720):
    sd.line([(0, y), (1280, y)], fill=(40 + y // 6, 90, 160 - y // 8))
sd.ellipse((420, 160, 860, 600), fill=(230, 80, 60))
sd.rectangle((520, 300, 760, 520), fill=(250, 220, 90))
subject.save(OUT / "bg-subject.png")
print(f"{len(truth)} fixtures")
