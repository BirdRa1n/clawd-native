// Records the original's destructive-command reminder, for crates/core/tests/reminder.rs.
// The commands come from the original's own reminder tests plus a hand list.
// Usage: node tools/record-reminder.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const { evaluatePermissionReminder } = require(path.join(upstream, "src/permission-reminder.js"));

const HAND = [
  "ls -la", "git status", "git push origin main", "git push --force origin main", "git push -f",
  "git push --force-with-lease", "git push origin --delete feature", "git branch -D old", "git branch -d old",
  "git reset --hard HEAD~1", "git reset --soft HEAD~1", "git filter-repo --path x", "rm -rf build", "rm -f a.txt",
  "rm a.txt", "rm -r dir", "git clean -fdx", "git clean -n", "npm publish", "pnpm publish", "cargo publish",
  "twine upload dist/*", "gem push x.gem", "gh repo delete me/x", "gh release delete v1", "gh repo create x --public",
  "gh repo edit --visibility public", "gh repo create x --private", "terraform destroy", "terraform plan",
  "kubectl delete pod x", "kubectl get pods", "psql -c 'DROP TABLE t'", "mysql -e 'truncate table t'",
  "echo 'DROP TABLE t'", "sqlite3 db 'select 1'", "echo npm publish", "git commit -m \"git push --force\"",
  "cd x && rm -rf y", "true; npm publish", "a | rm -rf x", "a || git push -f", "sudo rm -rf /", "sudo -E rm -rf x",
  "env rm -rf x", "FOO=1 rm -rf x", "nohup rm -rf x", "time cargo publish", "(rm -rf x)", "{ rm -rf x; }",
  "echo \"$(rm -rf x)\"", "echo `rm -rf x`", "echo $((1+2))", "sh -c 'rm -rf x'", "bash -c \"git push -f\"",
  "/bin/sh -c 'npm publish'", "sh -c \"sh -c 'rm -rf x'\"", "python3 -c 'rm -rf x'", "echo safe # && rm -rf x",
  "echo safe;# & rm -rf x", "echo safe\\\nrm -rf x", "echo docs\\; npm publish", "echo x &> log; rm -rf y",
  "echo x >& 2 && rm -rf y", "npm publish --dry-run & rm -rf ./data", "echo 'unterminated", "echo \"$(rm -rf x",
  "echo `rm -rf", "git commit -m \"$(cat <<'EOF'\nfix: don't (#1)\nEOF\n)\"", "cat <<'EOF'\nrm -rf x\nEOF",
  "rm -rf node_modules", "rm -rf /tmp/x", "npm publish --dry-run", "cargo publish --dry-run", "git push --force-with-lease origin main",
  "echo hi\nrm -rf x", "x=$(git push -f)", "echo ok\r# ; rm -rf x", "echo foo\\ # & rm -rf x", "RM -RF x", "  rm -rf x  ",
  "rm -Rf x", "rm --recursive x", "git -C repo push -f", "command rm -rf x", "exec rm -rf x",
];
const fromTests = [];
const source = fs.readFileSync(path.join(upstream, "test/permission-destructive-reminder.test.js"), "utf8");
for (const match of source.matchAll(/command:\s*("(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*')/g)) {
  try { fromTests.push(JSON.parse(match[1][0] === '"' ? match[1] : JSON.stringify(eval(match[1])))); } catch {}
}
const long = "echo " + "a".repeat(5000) + " && rm -rf x";
const longFirst = "rm -rf x && echo " + "a".repeat(5000);
const commands = [...new Set([...HAND, ...fromTests, long, longFirst])];

const cases = [];
for (const tool of ["Bash", "bash", "PowerShell", "Edit"]) {
  for (const command of tool === "Bash" ? commands : commands.slice(0, 12)) {
    const verdict = evaluatePermissionReminder(tool, { command });
    cases.push({ tool, command, hold: !!(verdict && verdict.hold), tag: verdict ? verdict.tag : null, excused: !!(verdict && !verdict.hold) });
  }
}
for (const [tool, input] of [["delete_file", { path: "x" }], ["Bash", { command: ["rm", "-rf", "x"] }], ["Bash", { command: 5 }], ["Bash", {}], ["Bash", { cmd: "rm -rf x" }], ["Bash", { command: "  ", cmd: "rm -rf x" }]]) {
  const verdict = evaluatePermissionReminder(tool, input);
  cases.push({ tool, input, hold: !!(verdict && verdict.hold), tag: verdict ? verdict.tag : null, excused: !!(verdict && !verdict.hold) });
}
const target = path.resolve(__dirname, "../crates/core/tests/reminder_cases.json");
fs.writeFileSync(target, JSON.stringify(cases, null, 1) + "\n");
console.log(`${cases.length} cases, ${cases.filter((c) => c.hold).length} held, ${cases.filter((c) => c.excused).length} excused`);
