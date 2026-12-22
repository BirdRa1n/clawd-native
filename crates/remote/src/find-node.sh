# Finds Node.js 18 or later: a command through SSH does not see what interactive shells set up.
try() {
  [ -n "$1" ] && [ -x "$1" ] || return 1
  found=$("$1" -p 'Number(process.versions.node.split(".")[0]) >= 18 ? process.execPath : ""' </dev/null 2>/dev/null)
  case "$found" in
    /*) printf 'clawd-native-answer:%s\n' "$found"; exit 0 ;;
  esac
}
try "$(command -v node 2>/dev/null)"
for path in /opt/homebrew/bin/node /usr/local/bin/node /usr/bin/node "$HOME"/.local/bin/node \
  "$HOME"/.volta/bin/node "$HOME"/.asdf/shims/node "$HOME"/.local/share/mise/shims/node \
  "$HOME"/.nvm/versions/node/*/bin/node "$HOME"/.local/share/fnm/node-versions/*/installation/bin/node \
  "$HOME"/.fnm/node-versions/*/installation/bin/node "$HOME"/n/bin/node /snap/bin/node; do
  try "$path"
done
echo 'clawd-native-answer:'
