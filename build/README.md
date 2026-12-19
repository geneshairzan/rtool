# Build

Release build and report the artifact path:

```bash
./build/release.sh
```

Debian packaging (mirrors the reference `rmux` project's `packaging/deb` layout):

```bash
./packaging/deb/build-deb.sh 0.2.0 amd64
```

The `.deb` lands at `app/target/deb-stage/rtool_<version>_amd64.deb`.
