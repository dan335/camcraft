// A PreToolUse hook for shell commands: the rules of CLAUDE.md that must hold
// every time, enforced rather than asked for.
//
//   1. Nothing launches the app (`camcraft-gui`): it opens a window on the
//      owner's desk. Building it and running its headless tests are fine.
//   2. An agent in a worktree (a working directory under `.claude/worktrees/`)
//      never pushes, never commits on `main`, and never points git at another
//      checkout to change it.
//
// It reads the hook's JSON from standard input and answers with a decision to
// deny, or with nothing. It matches the command's text, so it stops mistakes,
// not a determined workaround.

import { execFileSync } from 'node:child_process';

let text = '';
for await (const chunk of process.stdin) text += chunk;
const input = JSON.parse(text);
const command = String(input.tool_input?.command ?? '');
const cwd = String(input.cwd ?? process.cwd());

function deny(reason) {
  console.log(JSON.stringify({
    hookSpecificOutput: {
      hookEventName: 'PreToolUse',
      permissionDecision: 'deny',
      permissionDecisionReason: reason,
    },
  }));
  process.exit(0);
}

// The app as the program run: first in a command, or after a separator, the
// call operator or a word that starts a program; or `cargo run` of it. A path
// that only passes through its folder (`crates/camcraft-gui/src/...`) and a
// cargo `-p camcraft-gui` are not launches.
const STARTS = String.raw`(?:^|[;&|\n(]|\b(?:Start-Process|saps|start|Invoke-Item|ii|exec|nohup)\s+(?:-FilePath\s+)?)`;
const APP = String.raw`\s*&?\s*["']?(?:[^\s"';|&]*[\\/])?camcraft-gui(?:\.exe)?(?![\w.-]|\s*[\\/])`;
const launches = new RegExp(STARTS + APP, 'im').test(command)
  || /\bcargo\s+run\b[^;|&\n]*\bcamcraft-gui\b/i.test(command);
if (launches) {
  deny('CLAUDE.md: never launch the app (camcraft-gui). Its tests and UI snapshots run headless.');
}

// The worktree this command runs in, if it runs in one: its root, with
// forward slashes and in lower case, to compare paths with.
const flat = (path) => path.replace(/\\/g, '/').replace(/\/+$/, '').toLowerCase();
const own = flat(cwd).match(/^.*\/\.claude\/worktrees\/[^/]+/)?.[0];

// Git's options that take a value and come before its subcommand.
const WITH_VALUE = new Set(['-C', '-c', '--git-dir', '--work-tree', '--namespace', '--exec-path']);
// Subcommands that change a checkout or its branches.
const CHANGES = new Set(['commit', 'merge', 'rebase', 'reset', 'cherry-pick', 'revert', 'am', 'apply',
  'checkout', 'switch', 'restore', 'stash', 'tag', 'update-ref', 'add', 'rm', 'mv', 'clean']);
// Subcommands that add commits to the branch checked out.
const COMMITS = new Set(['commit', 'merge', 'cherry-pick', 'revert', 'am']);

// A git call's subcommand, and the other checkout it is pointed at, if its
// words say one outright: a path in a variable cannot be told and is let by.
function gitCall(words) {
  let elsewhere = false;
  for (let i = 0; i < words.length; i += 1) {
    const [name, joined] = words[i].split(/=(.*)/s);
    if (name === '-C' || name === '--git-dir' || name === '--work-tree') {
      const path = flat((joined ?? words[i + 1] ?? '').replace(/^["']|["']$/g, ''));
      const absolute = /^([a-z]:)?\//.test(path);
      if ((absolute && !path.startsWith(own)) || path.startsWith('..')) elsewhere = true;
    }
    if (WITH_VALUE.has(words[i])) i += 1;
    else if (!words[i].startsWith('-')) return { sub: words[i], rest: words.slice(i + 1), elsewhere };
  }
  return { sub: '', rest: [], elsewhere };
}

if (own) {
  // Each git call in the command, up to the next separator.
  for (const part of command.split(/[;&|\n]+/)) {
    const words = part.trim().split(/\s+/);
    const at = words.findIndex((w) => /^(?:.*[\\/])?git(?:\.exe)?$/i.test(w));
    if (at < 0) continue;
    const { sub, rest, elsewhere } = gitCall(words.slice(at + 1));
    if (sub === 'push') deny('CLAUDE.md: an agent in a worktree never pushes.');
    const moves = sub === 'branch' && rest.some((w) => /^-[fdDmM]$/.test(w));
    if (elsewhere && (CHANGES.has(sub) || moves)) {
      deny('CLAUDE.md: an agent in a worktree changes only its own checkout.');
    }
    if (COMMITS.has(sub) && !elsewhere) {
      let branch = '';
      try {
        branch = execFileSync('git', ['-C', cwd, 'branch', '--show-current'], {
          encoding: 'utf8',
          stdio: ['ignore', 'pipe', 'ignore'],
        }).trim();
      } catch {
        // Not a checkout git can read: nothing to guard.
      }
      if (branch === 'main') {
        deny('CLAUDE.md: an agent in a worktree never commits to main. Work on a branch of your own.');
      }
    }
  }
}
