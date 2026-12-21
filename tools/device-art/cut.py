import sys
from PIL import Image
from rembg import remove, new_session
src, out = r"C:\Users\gsbul\Desktop\Claude\Lazer\.ovis", sys.argv[1]
s = new_session("isnet-general-use")
jobs = {
  "mouse": ("paste-20261221-044248-bb96d771.jpg", (230, 560, 690, 1180), 0),
  "keyboard": ("paste-20261221-044246-789891ea.jpg", (140, 370, 800, 1570), 90),
  "firefly": ("paste-20261221-044247-7624bcf3.jpg", (40, 430, 850, 1480), 0),
}
for name, (f, box, rot) in jobs.items():
    im = Image.open(f"{src}\\{f}").convert("RGB").crop(box)
    if rot: im = im.rotate(rot, expand=True)
    im.save(f"{out}/{name}-crop.png")
    cut = remove(im, session=s, post_process_mask=True)
    cut.save(f"{out}/{name}-cut.png")
    bg = Image.new("RGBA", cut.size, (40, 44, 52, 255)); bg.alpha_composite(cut)
    bg.convert("RGB").save(f"{out}/{name}-view.png")
    print(name, cut.size)
