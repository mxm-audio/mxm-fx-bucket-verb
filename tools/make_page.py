"""P1's listening page and sheets, from the spike's renders (the workspace's rules: mxm-twf-synth's
tools/page.py for every page where the owner compares sounds, mxm-tools' sheets/sheets.py read
before anything reaches the owner). Run after the spike:

    cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_spike -- tools/data/spike
    python3 tools/make_page.py

Both tools are run as they are, from their checkouts beside this repository in the workspace; only
the page's header, button names and legend are set here, through the keys page.html reads from
page-data.js (title, eyebrow, lede, names, legend).
"""

import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
# The data folder: the spike's unless another is named (`python3 tools/make_page.py tools/data/tilt`).
DATA = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else HERE / "data" / "spike"
WS = HERE.parents[2]
PAGE = WS / "instruments" / "mxm-twf-synth" / "tools" / "page.py"
SHEETS = WS / "tools" / "mxm-tools" / "sheets" / "sheets.py"
STIMULI = [("clap", "Clap"), ("snare", "Snare"), ("drums", "Drum loop"), ("chord", "Held chord")]


def main():
    settings = [line.split("\t") for line in (DATA / "settings.tsv").read_text(encoding="utf-8").splitlines()[1:] if line]
    runs = [s[0] for s in settings]
    manifest = DATA / "stimuli.tsv"
    manifest.write_text(
        "# The spike's dry stimuli, synthesised by the spike itself.\n# name\tnote\tstrength\tpath\n"
        + "".join(f"{n}\t{label}\tdry\t{DATA / 'dry' / (n + '.wav')}\n" for n, label in STIMULI),
        encoding="utf-8",
    )
    subprocess.run([sys.executable, "-E", "-P", str(PAGE), str(manifest), str(DATA), *runs], check=True)

    out = DATA / "page"
    js = out / "page-data.js"
    head, body = js.read_text(encoding="utf-8").split("const DATA = ", 1)
    data = json.loads(body.rstrip().rstrip(";"))
    data["title"] = "Bucket verb: P1 listening"
    data["eyebrow"] = "mxm-fx-bucket-verb · P1 · every control's axis about Init"
    data["lede"] = ("Two MN3011 lines at Init, each setting changing one thing, each sound at Mix 0.5 against its dry "
                    "input. Mono here (the page sums line A and line B); the stereo files, A left and B right, are in "
                    "each setting's renders folder.")
    # A data folder may name its own header (header.json: title, eyebrow, lede).
    header = DATA / "header.json"
    if header.exists():
        data.update(json.loads(header.read_text(encoding="utf-8")))
    data["names"] = {s[0]: s[1] for s in settings}
    data["legend"] = [["Dry", "The dry input, no reverb"]] + [[s[1], s[2] or "—"] for s in settings]
    js.write_text(head + "const DATA = " + json.dumps(data, ensure_ascii=False, indent=1) + ";\n", encoding="utf-8")
    index = out / "index.html"
    index.write_text(index.read_text(encoding="utf-8").replace('["take", "Recording"]', '["take", "Dry"]'), encoding="utf-8")

    rows = DATA / "sheets.tsv"
    rows.write_text(
        "row\tcol\treference\tcandidate\n"
        + "".join(f"{s[1]}\t{label}\t{DATA / 'dry' / (n + '.wav')}\t{DATA / s[0] / 'renders' / (n + '.wav')}\n"
                  for s in settings for n, label in STIMULI),
        encoding="utf-8",
    )
    subprocess.run([sys.executable, str(SHEETS), "set", str(rows), str(DATA / "sheets"), "--title", data["title"],
                    "--names", "Dry,Reverb", "--span", "4", "--views", "hz-candidate,hz-difference"], check=True)
    print("PAGE:", (out / "index.html").as_uri())


if __name__ == "__main__":
    main()
