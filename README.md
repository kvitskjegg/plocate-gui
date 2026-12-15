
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
  <img src="https://img.shields.io/badge/Ubuntu-supported-E95420">
  <img src="https://img.shields.io/badge/Rust-Slint-orange">
  <img src="https://img.shields.io/badge/license-GPL--3.0-blue">
</p>

A lightweight graphical file search frontend for plocate,
written in Rust using the Slint graphical toolkit.

Designed to provide fast, simple and intuitive file searching
across Linux desktop environments.

Part of the **Linux Desktop Tools** project.

## Download & Installation

### openSUSE

[![Download for openSUSE](https://img.shields.io/badge/Download_for-openSUSE-73ba25?style=for-the-badge&logo=opensuse&logoColor=white)](https://software.opensuse.org/download.html?project=home%3Abjarte_k&package=plocate-gui)

Available for:

- openSUSE Tumbleweed
- openSUSE Slowroll
- openSUSE Leap 16.0

Select your distribution and follow the installation instructions.

### Ubuntu

[![Download for Ubuntu](https://img.shields.io/badge/Download_for-Ubuntu-E95420?style=for-the-badge&logo=ubuntu&logoColor=white)](https://github.com/kvitskjegg/plocate-gui/releases/download/v0.3.1/plocate-gui_0.3.1_amd64.deb)

Built and tested on Ubuntu 26.04.1 LTS (64-bit).

Download the DEB package and install it using:

```bash
sudo apt install ./plocate-gui_0.3.1_amd64.deb
```

- Native DEB package.
- Automatic dependency handling through APT.
- Desktop menu integration.
- No Rust or Cargo installation required.

Other Debian-based distributions have not yet been tested.

### Other Linux distributions

[![Download source code](https://img.shields.io/badge/Download-Source_code-555555?style=for-the-badge&logo=github)](https://github.com/kvitskjegg/plocate-gui/releases)

Plocate GUI can also be built from source on other Linux
distributions with the required dependencies.

## Features

- Fast indexed file and directory searches.
- Personal and system search databases.
- Database creation and management.
- Ranked search results.
- Advanced search filters.
- Saved search preferences.
- Open files and folders directly.
- Open file locations in the file manager.
- Copy file paths to the clipboard.
- Background searching and indexing.
- English, Norwegian Nynorsk and Norwegian Bokmål.

## Colour themes

- SUSE Green
- Plasma Purple
- Light
- Midnight Black

## What's new in version 0.3.1

- Added native Ubuntu support.
- Improved system database detection.
- Fixed database status reporting on systems with
  restricted database permissions.
- Preserved the original plocate security model.
- Added native DEB packaging.

## Building from source

Install Rust, Cargo, plocate and the required system libraries.

```bash
git clone https://github.com/kvitskjegg/plocate-gui.git
cd plocate-gui
cargo build --release
```

Run the application:

```bash
./target/release/plocate-gui
```

## Building a DEB package

On Ubuntu, install the required build and packaging tools,
then run:

```bash
./prepare-deb.sh
```

The generated package will be available in the `dist` directory.

## Runtime dependencies

- plocate
- systemd
- coreutils
- xdg-utils
- pkexec
- wl-clipboard (recommended)

## Links

- [Linux Desktop Tools](https://linuxdesktoptools.rf.gd)
- [GitHub Releases](https://github.com/kvitskjegg/plocate-gui/releases)
- [openSUSE Build Service](https://build.opensuse.org/package/show/home:bjarte_k/plocate-gui)
- [Report an issue](https://github.com/kvitskjegg/plocate-gui/issues)

## Author

Developed by Bjarte Kaldestad.

## License

GPL-3.0-or-later
