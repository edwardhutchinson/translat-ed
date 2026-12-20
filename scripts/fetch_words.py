#!/usr/bin/env python3
"""Fetch the German word list into the app's data folder. Safe to run again."""

import csv
import hashlib
import io
import os
import subprocess
from pathlib import Path

COMMIT = "4f1484f42db816c690013e9e3d68c8a59da48aa8"
SHA256 = "df6f0b4507be337387eeb4c02752fd7b9c5a0641344b2299be740e5eb74fb381"
URL = (
    "https://raw.githubusercontent.com/hasharmujahid/deutsch-karten/"
    f"{COMMIT}/out/german_vocab_a1_c2.csv"
)
COLUMNS = ["id", "word", "article", "plural", "english", "example_de", "example_en", "rank"]


def main():
    data_dir = Path(
        os.environ.get("TRANSLAT_ED_DATA_DIR")
        or Path.home() / "Library/Application Support/translat-ed"
    )

    # curl uses the system certificates, which some Python installs can't find.
    download = subprocess.run(["curl", "-fsSL", URL], stdout=subprocess.PIPE)
    if download.returncode != 0:
        raise SystemExit("Couldn't download the word list. Nothing was changed.")
    if hashlib.sha256(download.stdout).hexdigest() != SHA256:
        raise SystemExit("The download isn't the expected file. Nothing was changed.")

    rows = csv.DictReader(io.StringIO(download.stdout.decode("utf-8-sig"), newline=""))
    words = [row for row in rows if row["source"] == "goethe-5000"]

    data_dir.mkdir(parents=True, exist_ok=True)
    path = data_dir / "words.csv"
    # Swap the file in whole, so a stopped run can't leave half a list.
    partial = data_dir / "words.csv.partial"
    with partial.open("w", encoding="utf-8", newline="") as file:
        writer = csv.DictWriter(file, COLUMNS, extrasaction="ignore", lineterminator="\n")
        writer.writeheader()
        writer.writerows(words)
    partial.replace(path)
    print(f"Saved {len(words)} words to {path}")


if __name__ == "__main__":
    main()
