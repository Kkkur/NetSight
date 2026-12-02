import os
import subprocess
import tempfile
from pathlib import Path

from PIL import Image

HERE = Path(__file__).parent
SVG = HERE / "icon.svg"
BROWSERS = [
    Path(os.environ.get("ProgramFiles(x86)", "")) / "Microsoft/Edge/Application/msedge.exe",
    Path(os.environ.get("ProgramFiles", "")) / "Microsoft/Edge/Application/msedge.exe",
    Path(os.environ.get("ProgramFiles", "")) / "Google/Chrome/Application/chrome.exe",
]


def render(size):
    browser = next((b for b in BROWSERS if b.is_file()), None)
    if browser is None:
        raise SystemExit("Needs Edge or Chrome to render icon.svg")
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "icon.png"
        subprocess.run(
            [
                str(browser),
                "--headless=new",
                "--disable-gpu",
                "--hide-scrollbars",
                "--force-device-scale-factor=1",
                "--default-background-color=00000000",
                f"--window-size={size},{size}",
                f"--user-data-dir={Path(tmp) / 'profile'}",
                f"--screenshot={out}",
                SVG.resolve().as_uri(),
            ],
            check=True,
            capture_output=True,
        )
        return Image.open(out).convert("RGBA").copy()


def main():
    img = render(1024)
    img.save(HERE / "icon_1024.png")
    img.resize((96, 96), Image.LANCZOS).save(HERE / "logo_96.png")
    img.save(HERE / "netsight.ico", sizes=[(s, s) for s in (16, 20, 24, 32, 40, 48, 64, 128, 256)])


if __name__ == "__main__":
    main()
