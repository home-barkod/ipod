set -e
cd "$(dirname "$0")"
cargo --version
if [ "$(uname)" = NetBSD ]; then
    export RUSTFLAGS="-C link-arg=-Wl,-R/usr/pkg/lib -C link-arg=-Wl,-R/usr/X11R7/lib"
fi
cargo build --release
mkdir -p "$HOME/.local/bin" "$HOME/.local/share/ipod"
pkill -x ipod || true
cp target/release/ipod "$HOME/.local/share/ipod/ipod"
cat > "$HOME/.local/bin/ipod" <<'END'
#!/bin/sh
bin="$HOME/.local/share/ipod/ipod"
"$bin" --check "$@" || exit 1
case " $* " in
    *" -n "*) ;;
    *) pkill -f "$bin" ;;
esac
nohup "$bin" "$@" >/dev/null 2>&1 &
END
chmod +x "$HOME/.local/bin/ipod"

add_line() {
    grep -qsF "$2" "$1" || printf '\n%s\n' "$2" >> "$1"
}
posix='export PATH="$HOME/.local/bin:$PATH"'
add_line "$HOME/.profile" "$posix"
add_line "${ZDOTDIR:-$HOME}/.zshrc" "$posix"
add_line "$HOME/.bashrc" "$posix"
if [ -f "$HOME/.bash_profile" ]; then add_line "$HOME/.bash_profile" "$posix"; fi
mkdir -p "$HOME/.config/fish/conf.d"
echo 'set -gx PATH $HOME/.local/bin $PATH' > "$HOME/.config/fish/conf.d/ipod.fish"
for rc in "$HOME/.cshrc" "$HOME/.tcshrc"; do
    if [ -f "$rc" ]; then add_line "$rc" 'set path = ($HOME/.local/bin $path)'; fi
done
echo "Installed. Open a new terminal and type: ipod"
