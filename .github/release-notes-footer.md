## Which file is for which system

| File | For |
|---|---|
| `sc-blackbox-mcp-windows-x86_64.zip` | Windows, 64-bit Intel or AMD |
| `sc-blackbox-mcp-macos-arm64.tar.gz` | macOS, Apple silicon |
| `sc-blackbox-mcp-macos-x86_64.tar.gz` | macOS, Intel |
| `sc-blackbox-mcp-linux-x86_64.tar.gz` | Linux, 64-bit Intel or AMD |
| `sc-blackbox-skill.zip` | The skill folder `sc-blackbox`, for an agent that takes a skill as a file |
| `sc-blackbox-mcp.cdx.json` | The Rust crates the program is built from, as a CycloneDX SBOM |
| `coverage.json` | How much of the Rust code the tests run, for the badge in the README |
| `SHA256SUMS` | The SHA-256 checksum of each file above |
| `sc-blackbox-mcp.intoto.jsonl` | The attestations of the files above, as one signed file |

Each file of this release also has a build provenance attestation: a record, signed through GitHub, that the release workflow of this repository built that exact file. [Check your download](https://github.com/eugenebednik/sc-blackbox-mcp/blob/main/docs/install.md#check-your-download) says how to check a file against its checksum and its attestation. [Installing](https://github.com/eugenebednik/sc-blackbox-mcp/blob/main/docs/install.md) says where to put the program, and what your system shows for a program that is not signed.

What changed in each version is in [CHANGELOG.md](https://github.com/eugenebednik/sc-blackbox-mcp/blob/main/CHANGELOG.md).

This project is unofficial and independent. It is neither endorsed nor supported by Roberts Space Industries or Cloud Imperium Games.
