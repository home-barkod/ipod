# ipod

A small now-playing widget shaped like an iPod, written in Rust with GTK 4.

## Install

Put `ipod.zip` in `~/Downloads`, run the line for your system, then open a new terminal and type `ipod`.
The same line works in bash, zsh, fish, sh, ksh and tcsh.

### Linux

Arch, CachyOS, EndeavourOS, Manjaro (if you use rustup, remove `rust` from the line):

    cd ~/Downloads && sudo pacman -S --needed rust gtk4 base-devel unzip && unzip -o ipod.zip && sh ipod/install.sh

Debian 13+, Ubuntu 24.04+, Mint 22+:

    cd ~/Downloads && sudo apt update && sudo apt install -y cargo libgtk-4-dev build-essential unzip && unzip -o ipod.zip && sh ipod/install.sh

Fedora:

    cd ~/Downloads && sudo dnf install -y cargo gtk4-devel gcc unzip && unzip -o ipod.zip && sh ipod/install.sh

openSUSE:

    cd ~/Downloads && sudo zypper install -y cargo gtk4-devel gcc unzip && unzip -o ipod.zip && sh ipod/install.sh

Void:

    cd ~/Downloads && sudo xbps-install -S cargo gtk4-devel pkg-config base-devel unzip && unzip -o ipod.zip && sh ipod/install.sh

Alpine:

    cd ~/Downloads && doas apk add cargo gtk4.0-dev build-base unzip && unzip -o ipod.zip && sh ipod/install.sh

### FreeBSD (untested)

    cd ~/Downloads && su root -c 'pkg install -y rust gtk4 pkgconf unzip' && unzip -o ipod.zip && sh ipod/install.sh

### OpenBSD (untested, needs doas set up)

    cd ~/Downloads && doas pkg_add rust gtk+4 unzip && unzip -o ipod.zip && sh ipod/install.sh

### NetBSD (untested, needs pkgin)

    cd ~/Downloads && su root -c 'pkgin -y install rust gtk4 pkgconf unzip' && unzip -o ipod.zip && sh ipod/install.sh

## Windows, macOS, iOS

Not supported. The app reads and controls music through MPRIS over D-Bus, which Windows, macOS and iOS players don't use.
Supporting Windows or macOS needs a separate media backend.

## Use

- Previous, next, play/pause and the center button control your player.
- Drag any other part to move it.
- Mouse wheel resizes it.
- Esc closes it.

It needs a graphical session with D-Bus and a player that supports MPRIS.
