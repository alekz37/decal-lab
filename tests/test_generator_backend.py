from pathlib import Path

import generator_backend as gb


def test_generated_preview_files_skips_tmp_and_vanishing_files(tmp_path, monkeypatch):
    monkeypatch.setattr(gb, "PREVIEW_DIR", tmp_path)
    img = tmp_path / "capannelle 1.jpg"
    img.write_bytes(b"img")
    stem = gb._preview_stem(img)

    good = tmp_path / f"{stem}.preview.png"
    good.write_bytes(b"png")
    tmp_file = tmp_path / f"{stem}.preview.14908.tmp.png"
    tmp_file.write_bytes(b"tmp")
    vanishing = tmp_path / f"{stem}.preview.vanish.png"
    vanishing.write_bytes(b"vanish")

    orig_stat = Path.stat

    def flaky_stat(self, *args, **kwargs):
        if self.name == vanishing.name:
            raise FileNotFoundError(self)
        return orig_stat(self, *args, **kwargs)

    monkeypatch.setattr(Path, "stat", flaky_stat)

    found = gb.generated_preview_files(img)
    assert found == [good]
