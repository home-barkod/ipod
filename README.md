# ipod

<img width="893" height="873" alt="resim" src="https://github.com/user-attachments/assets/c3585d4e-e31e-4311-934e-e6c067517f54" />

A desktop widget that looks like an iPod. It shows the current song and a progress bar, and its click wheel controls your music player, the position in the song and that player's volume. Written in Rust with GTK 4.

## Requirements

A graphical session with D-Bus, and a music player that supports MPRIS. Volume control changes only the music player, using `pactl` or the player's MPRIS volume.

## Install

Run the command for your system. It installs what is needed, clones this repository and builds the app.

Arch, CachyOS, EndeavourOS or Manjaro (leave out `rust` if you use rustup):

    sudo pacman -S --needed rust gtk4 base-devel git && git clone https://github.com/home-barkod/ipod && sh ipod/install.sh

Debian 13, Ubuntu 24.04, Mint 22, or newer:

    sudo apt update && sudo apt install -y cargo libgtk-4-dev build-essential git && git clone https://github.com/home-barkod/ipod && sh ipod/install.sh

Fedora:

    sudo dnf install -y cargo gtk4-devel gcc git && git clone https://github.com/home-barkod/ipod && sh ipod/install.sh

openSUSE:

    sudo zypper install -y cargo gtk4-devel gcc git && git clone https://github.com/home-barkod/ipod && sh ipod/install.sh

Void:

    sudo xbps-install -S cargo gtk4-devel pkg-config base-devel git && git clone https://github.com/home-barkod/ipod && sh ipod/install.sh

Alpine:

    doas apk add cargo gtk4.0-dev build-base git && git clone https://github.com/home-barkod/ipod && sh ipod/install.sh

FreeBSD:

    su root -c 'pkg install -y rust gtk4 pkgconf git' && git clone https://github.com/home-barkod/ipod && sh ipod/install.sh

OpenBSD (set up doas first):

    doas pkg_add rust gtk+4 git && git clone https://github.com/home-barkod/ipod && sh ipod/install.sh

NetBSD (needs pkgin):

    su root -c 'pkgin -y install rust gtk4 pkgconf git' && git clone https://github.com/home-barkod/ipod && sh ipod/install.sh

The build has been tested on Ubuntu 24.04. The commands for other systems are untested.

Windows, macOS and iOS are not supported because their music players do not use MPRIS.

## Looks

| Command | Look |
| --- | --- |
| `ipod` or `ipod -m clear` | Transparent, the default |
| `ipod -m classic` | Silver, upright |
| `ipod -m wide` | Black, sideways |
| `ipod -m white` | White, sideways |
| `ipod -m slim` | Black, tall |
| `ipod -m bw` | Transparent, black and white |

Running `ipod` again replaces the open one. Add `-n` to open another next to it, for example `ipod -n -m slim`.

## Controls

| Input | Action |
| --- | --- |
| MUSIC on `wide` | Same as MENU |
| Previous, next | Change track |
| Circle clockwise, starting on MENU | Volume up (one full circle is 100%) |
| Circle counterclockwise, starting on MENU | Volume down (one full circle is 100%) |
| Circle clockwise, starting on play/pause | Fast forward (one full circle is the whole song) |
| Circle counterclockwise, starting on play/pause | Rewind (one full circle is the whole song) |
| Play/pause or center button | Play or pause |
| Drag anywhere else | Move the window |
| Mouse wheel | Resize |
| Esc | Close |

Seeking starts from the current position and stops at the beginning or the end of the song, so circling never skips to another track. The progress bar and the times follow your finger while you circle.

Previous, next, play/pause and the center button act when you release them. A circle of at least 15 degrees seeks and does not play or pause. Seeking needs a player that reports the song length and allows seeking over MPRIS.
