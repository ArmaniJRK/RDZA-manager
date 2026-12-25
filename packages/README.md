# Imported language ports

The Kotlin/JVM and Node.js communicator cores are vendored here as independent RDZA packages.

- `communicator-kotlin/`: pure Kotlin/JVM sources, CLI build and upstream core tests.
- `communicator-node/`: Node.js ES modules, package metadata and upstream core/parity tests.

Upstream source: https://github.com/ArmaniJRK/dyskretny-komunikator

These are application packages, not RDZA's own runtime or package-manager dependencies. Their source is kept separate from `src/` so that communicator-specific code cannot silently become part of the manager executable.

Build and test:

```sh
rdza build --dir packages/communicator-kotlin
rdza clean --dir packages/communicator-kotlin
rdza build --dir packages/communicator-node
rdza clean --dir packages/communicator-node
```

Kotlin requires JDK 17+ and `kotlinc`. Node requires Node.js >=18 and npm. No Android app resources, signing material, credentials or device-specific configuration are imported.
