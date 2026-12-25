# RDZA three-repository sync agent

The agent is intended to run locally in Termux and synchronize only
`automation/rdza-sync-agent-live` across:

- this local RDZA checkout;
- `ArmaniJRK/RDZA-manager` on GitHub (remote name `github`);
- `c4hwdp-group/rdza-rust-packet-manager` on GitLab (remote name `gitlab`).

It polls every 20 seconds by default. It never uses force-push, deletes branches,
or merges unrelated/divergent histories. If a remote has diverged, the cycle is
logged and stopped safely.

## One-time Termux setup

Run these commands from the RDZA repository. The two private keys belong to the
sync agent and are separate from the user's normal SSH key.

```bash
mkdir -p "$HOME/.ssh"
chmod 700 "$HOME/.ssh"
ssh-keygen -t ed25519 -a 64 -f "$HOME/.ssh/rdza-sync-agent-github" -C "rdza-sync-agent-github"
ssh-keygen -t ed25519 -a 64 -f "$HOME/.ssh/rdza-sync-agent-gitlab" -C "rdza-sync-agent-gitlab"
eval "$(ssh-agent -s)"
ssh-add "$HOME/.ssh/rdza-sync-agent-github" "$HOME/.ssh/rdza-sync-agent-gitlab"
```

Add the contents of the two `.pub` files as write-enabled deploy keys to their
respective repositories. Never upload or paste the private key files.

Configure SSH aliases:

```sshconfig
Host rdza-github
  HostName github.com
  User git
  IdentityFile ~/.ssh/rdza-sync-agent-github
  IdentitiesOnly yes
  BatchMode yes

Host rdza-gitlab
  HostName gitlab.com
  User git
  IdentityFile ~/.ssh/rdza-sync-agent-gitlab
  IdentitiesOnly yes
  BatchMode yes
```

Then set the remotes and check access:

```bash
git remote set-url github git@rdza-github:ArmaniJRK/RDZA-manager.git
git remote set-url gitlab git@rdza-gitlab:c4hwdp-group/rdza-rust-packet-manager.git
ssh -T rdza-github
ssh -T rdza-gitlab
```

## Create the local agent branch from the GitHub branch

This makes the new branch share the exact same starting commit as GitHub.
It does not change `main` or `fix/archive-security`.

```bash
git fetch github
git switch -c automation/rdza-sync-agent-live github/automation/rdza-sync-agent-live
```

The first agent cycle creates the matching GitLab branch from this local branch
if it does not exist. The script refuses to run on any other branch.

## Start and stop

```bash
bash scripts/rdza-sync-agent.sh
```

To run it in the background:

```bash
mkdir -p "$HOME/.local/state/rdza-sync-agent-live"
nohup bash scripts/rdza-sync-agent.sh >/dev/null 2>&1 &
echo $! > "$HOME/.local/state/rdza-sync-agent-live/agent.pid"
```

Request a graceful stop (the agent exits on its next polling check):

```bash
touch "$HOME/.local/state/rdza-sync-agent-live/stop"
```

View its log:

```bash
tail -f "$HOME/.local/state/rdza-sync-agent-live/agent.log"
```

## Safety and scope

- Only the dedicated automation branch is touched.
- Only allowlisted source, documentation, tests, scripts, manifests and CI files
  are eligible for automatic local commits.
- Environment files, private keys, keystores, credentials, build output and
  arbitrary untracked files are excluded; remaining uncommitted files pause sync.
- Both remotes must expose SHA-256 object IDs, matching this local repository.
- Remote changes are integrated only with fast-forward merges. A divergence,
  authentication failure, network error or rejected push is logged; it is never
  resolved by force-push.
- The agent must be running on the Android/Termux device. GitHub Actions cron
  cannot provide a 20-second polling interval, and Android may suspend or kill
  background processes.

The GitLab branch is created by the agent on its first successful push. A GitLab
runner quota failure is external to this agent and does not change repository
synchronization state.
