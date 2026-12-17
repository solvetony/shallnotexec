# ShallNotExec

Your repository shall not execute without permission.

ShallNotExec helps you review repository settings that can start programs automatically. It checks Git execution settings before Git runs and shows workspace and AI agent instruction findings in VS Code. You install it through these components:

- **Git wrapper** checks Git configuration and hooks before Git runs. It blocks unapproved executable settings on Git calls routed through its `git` link. It works without VS Code or Node.js.
- **VS Code extension** shows findings from workspace settings and AI agent instruction files. It offers inspection and review commands. Its workspace and agent findings are advisory.

## Install on Linux

1. From a trusted checkout, verify and install the prebuilt Linux x86-64 Git wrapper. Git must be installed at `/usr/bin/git`.

   ```sh
   sha256sum -c dist/SHA256SUMS
   export PATH="$HOME/.local/bin:$PATH"
   sh scripts/install.sh
   hash -r
   shallnotexec doctor
   ```

2. Install the published VS Code extension in the VS Code host where you work.

   ```sh
   code --install-extension shallnotexec.shallnotexec
   ```

   You can also search the Extensions view for **ShallNotExec** by publisher **shallnotexec**.

3. Set VS Code user `git.path` to the absolute path of the installed link, such as `/home/vscode/.local/bin/git`. Confirm `command -v git` points to that link.

For Docker, Dev Containers, source builds, approvals, and uninstall steps, see [INSTALL.md](INSTALL.md).

Experimental Linux implementation. Read [security boundaries](SECURITY.md) and [coverage](PROGRESS.md) before use.

## Native commands

Run `shallnotexec inspect /path/to/project` to review the Git execution context. Direct calls to `/usr/bin/git` bypass the wrapper.

Management emits JSON on success. Use version, status, policy show, policy validate, approvals list and approvals revoke ID. Run `shallnotexec approve /path/to/project` from a terminal. The review displays escaped file contents that may contain sensitive values. Approval grants execution for the complete snapshot. Check programs referenced by approved settings separately. Changes to the inspected file set, hashes, paths or policy require fresh review.

The mode defaults to enforcement. Copy policies/git.json to ~/.config/shallnotexec/policy.json and set mode to audit for advisory execution. /etc/shallnotexec/policy.json takes precedence. The directory under HOME must be private (0700), writable for approvals and outside the repository. Keep HOME, PATH, XDG_CONFIG_HOME and system config trusted. The compiled Git path is fixed to the Linux distribution location. Installing over another Git wrapper is unsupported.

## Docker and Dev Containers

```sh
docker build -f docker/Dockerfile -t shallnotexec:local .
docker build -f docker/example.Dockerfile -t protected-dev .
sh scripts/feature.sh
```

Build the example for the current architecture. For both architectures use Buildx with native workers or QEMU. The scratch stage distributes the binary only. Install Git first in each target. Alpine builds target musl. Use a trusted Dev Container definition with the generated features/shallnotexec directory copied under .devcontainer/features. Add "features": {"./features/shallnotexec":{"mode":"enforcement"}}. Install the VSIX separately in the desired extension host. Mount a private user-owned volume at ~/.config/shallnotexec using the container user's absolute home path to retain approvals. Administrator policy may be mounted read-only. Root with write access can disable protection. Inspect host configuration before building or attaching.

## Workspace review

Use Node 24+ and run

```sh
npm ci --ignore-scripts
node packages/cli/index.js /path/to/project
sh scripts/package.sh
code --install-extension dist/shallnotexec.vsix
```

CLI exit codes are 0 for no findings within scope, 1 for findings and 2 for incomplete inspection. Use native inspect separately for Git. Run ShallNotExec commands from the Command Palette. Open Protected Workspace inspects first and refuses in-place opening. Select plain text review to preview flagged files without opening the directory. The extension runs in the workspace host. Use an empty local window for pre-build review. Manual tasks, agents and approval prompts remain under developer control.

Review Instruction with AI sends only the displayed request after confirmation using a developer-supplied HTTPS chat completions endpoint. Review redactions carefully. The endpoint-specific API key is stored in VS Code SecretStorage. Findings have no authority to approve files. For development research use public documentation and synthetic material only. Independently confirm proposed rules against primary sources and require manual review and regression coverage before release.

## Distribution

Build outputs go under dist. The GitHub workflow prepares OCI archives, Feature, native binaries, VSIX, SPDX inventory and checksums. Version tags request signed provenance and a draft release. Verify provenance before installing and restore executable permissions on downloaded binaries. No registry publication is configured.
