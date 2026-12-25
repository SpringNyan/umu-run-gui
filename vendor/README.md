# Embedded umu-run

`umu-run-1.4.4` is the official umu-launcher Python zipapp, taken from:

- Release: https://github.com/Open-Wine-Components/umu-launcher/releases/tag/1.4.4
- Asset: `umu-launcher-1.4.4-zipapp.tar` → `umu/umu-run`

It bundles the `umu` package together with its Python dependencies
(`python-xlib`, `urllib3`, `truststore`, `six`) and is executed with the
system `python3` (>= 3.10).

The zipapp is embedded into the `umu-run-gui` binary and extracted to
`$XDG_DATA_HOME/umu-run-gui/runtime/umu-run-1.4.4` (or
`~/.local/share/umu-run-gui/runtime/umu-run-1.4.4`) on first launch.

SHA-256 of `umu-run-1.4.4`:

```text
d0005a58602041229cc467dab03dc0c0b9e8cce09a8145b16b7683244cf17804
```

License: GPL-3.0-or-later, see `LICENSE.umu-launcher` and
https://github.com/Open-Wine-Components/umu-launcher.
