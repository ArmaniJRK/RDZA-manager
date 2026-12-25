# Communicator Node.js package

Vendored Node.js ES-module core from [dyskretny-komunikator](https://github.com/ArmaniJRK/dyskretny-komunikator/tree/main/node).

Requirements: Node.js >=18 and npm. No third-party npm dependencies are required by the core package.

```sh
node --version
npm test
node src/main.js ksiazka
```

RDZA integration:

```sh
rdza doctor
rdza build --dir packages/communicator-node
rdza run communicator-node ksiazka
```

The upstream README is retained as `README.upstream.md`. RDZA's npm backend runs the package's build script when present, otherwise its test script.
