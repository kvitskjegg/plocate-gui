cat > README.md <<'EOF'
# Plocate GUI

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
