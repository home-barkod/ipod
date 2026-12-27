# ipod

https://github.com/user-attachments/assets/85a87878-b2d9-4776-8324-5f583592a40a

A desktop widget that looks like an iPod. It shows the current song and a progress bar, and its click wheel controls your music player and volume. Written in Rust with GTK 4.

## Requirements

A graphical session with D-Bus, and a music player that supports MPRIS. Volume control uses `wpctl`, `pactl`, `sndioctl` or `mixer`.

## Install

Download `ipod.zip` to `~/Downloads` and run the command for your system.

Arch, CachyOS, EndeavourOS or Manjaro (leave out `rust` if you use rustup):

    cd ~/Downloads && sudo pacman -S --needed rust gtk4 base-devel unzip && unzip -o ipod.zip && sh ipod/install.sh

Debian 13, Ubuntu 24.04, Mint 22, or newer:

    cd ~/Downloads && sudo apt update && sudo apt install -y cargo libgtk-4-dev build-essential unzip && unzip -o ipod.zip && sh ipod/install.sh

Fedora:

    cd ~/Downloads && sudo dnf install -y cargo gtk4-devel gcc unzip && unzip -o ipod.zip && sh ipod/install.sh

openSUSE:

    cd ~/Downloads && sudo zypper install -y cargo gtk4-devel gcc unzip && unzip -o ipod.zip && sh ipod/install.sh

Void:

    cd ~/Downloads && sudo xbps-install -S cargo gtk4-devel pkg-config base-devel unzip && unzip -o ipod.zip && sh ipod/install.sh

Alpine:

    cd ~/Downloads && doas apk add cargo gtk4.0-dev build-base unzip && unzip -o ipod.zip && sh ipod/install.sh

FreeBSD:

    cd ~/Downloads && su root -c 'pkg install -y rust gtk4 pkgconf unzip' && unzip -o ipod.zip && sh ipod/install.sh

OpenBSD (set up doas first):

    cd ~/Downloads && doas pkg_add rust gtk+4 unzip && unzip -o ipod.zip && sh ipod/install.sh

NetBSD (needs pkgin):

    cd ~/Downloads && su root -c 'pkgin -y install rust gtk4 pkgconf unzip' && unzip -o ipod.zip && sh ipod/install.sh

The build has been tested on Ubuntu 24.04. The commands for other systems are untested.

Windows, macOS and iOS are not supported because their music players do not use MPRIS.

## Usage

Type "ipod" on your terminal

## Controls

| Input | Action |
| --- | --- |
| Previous, next | Change track |
| Circle clockwise, starting on MENU | Volume up (one full circle is 100%) |
| Circle counterclockwise, starting on MENU | Volume down (one full circle is 100%) |
| Play/pause or center button | Play or pause |
| Drag anywhere else | Move the window |
| Mouse wheel | Resize |
| Esc | Close |
