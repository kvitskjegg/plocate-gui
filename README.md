cat > README.md <<'EOF'
# Plocate GUI

<p align="center">
  <img src="assets/plocate-gui.png" width="96" alt="Plocate GUI">
</p>

<h1 align="center">Plocate GUI</h1>

<p align="center">
  Find your files. Fast and simple.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-0.3.1-blue">
  <img src="https://img.shields.io/badge/openSUSE-supported-73ba25">
  <img src="https://img.shields.io/badge/Rust-Slint-orange">
  <img src="https://img.shields.io/badge/license-GPL--3.0-blue">
</p>

A lightweight graphical file search frontend for plocate,
written in Rust using the Slint graphical toolkit.

## Download & Installation

### openSUSE (recommended)

[![Download for openSUSE](https://img.shields.io/badge/Download_for-openSUSE-73ba25?style=for-the-badge&logo=opensuse&logoColor=white)](https://software.opensuse.org/download.html?project=home%3Abjarte_k&package=plocate-gui)

Available for:

- openSUSE Tumbleweed
- openSUSE Slowroll
- openSUSE Leap 16.0

Select your distribution and follow the installation instructions.

### Other Linux distributions

[![Download source code](https://img.shields.io/badge/Download-Source_code-555555?style=for-the-badge&logo=github)](https://github.com/kvitskjegg/plocale-gui/releases)

Select the latest release and download the source code
in ZIP or tar.gz format.

Extract the archive, open a terminal in the extracted
directory and run:

```bash
cargo build --release
./target/release/plocate-gui
```

Rust, Cargo, plocate and the required system libraries
must be installed.

A lightweight graphical file search frontend for plocate,
written in Rust using the Slint graphical toolkit.

Designed for openSUSE and KDE Plasma.

## Features

- Fast indexed file and directory searches
- Personal and system search databases
- Database management
- Ranked search results
- Advanced search filters
- Saved search preferences
- Open files and folders directly
- Open file locations in the file manager
- Copy file paths to the clipboard
- Background searching and indexing
- English, Norwegian Nynorsk and Norwegian Bokmal

## Colour themes

- SUSE Green
- Plasma Purple
- Light
- Midnight Black

## Building from source

    cargo build --release

## Running

    ./target/release/plocate-gui

## Runtime dependencies

- plocate
- systemd
- coreutils
- xdg-utils
- pkexec
- wl-clipboard (recommended)

## openSUSE packages

https://build.opensuse.org/package/show/home:bjarte_k/plocate-gui

## Author

Bjarte Kaldestad

## License

GPL-3.0-or-later
EOF
