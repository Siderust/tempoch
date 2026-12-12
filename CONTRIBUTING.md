# Contributing to tempoch

Use English [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) for commits and PR titles. Fill in the organization PR template with the motivation, validation evidence, and any breaking changes or migration steps.

Initialize the pinned DevOps submodule with `git submodule update --init --recursive`. Follow the [shared release guide](https://github.com/Siderust/DevOps/blob/bb80c9121dfe8e4a0eda571a1963435b0cebdd2b/README.md#local-development-and-releases) to install Commitizen and rehearse a release. Use Rust and Cargo 1.99.0 for release preparation.

Commitizen determines the release version and generates the changelog. Commitizen updates the version fields in the Cargo manifests, including internal dependencies. The shared DevOps hook updates the workspace lockfile. The C ABI version is derived from the FFI crate's Cargo package version at compile time. The validation crate has an independent version.

The shared publication workflow uses the organization secret `CARGO_REGISTRY_TOKEN` to publish `tempoch-core`, `tempoch`, and `tempoch-ffi` in Cargo dependency order. To recover a partial publication, dispatch the workflow from `main` with the original tag, the release commit SHA, and the still-missing package names.

Integrate with a merge commit using the Conventional Commit PR title as its subject. GitHub pre-fills this subject, and the push audit validates it along with the other commits introduced to `main`. Preserve the original Commitizen commit on release PRs so the release tag resolves to a commit on `main`.

The workflow creates the GitHub Release after the required crates are visible. For a tagged release whose crates are already available, dispatch the publication workflow from `main` with the original tag and commit SHA, enable **Finalize the GitHub Release without uploading crates**, and leave the pending package list empty.
