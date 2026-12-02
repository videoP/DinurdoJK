# Vercidium Audio runtime

`vaudionative.dll.gpg` is the Vercidium 3D production Windows x64 runtime
(`3d/native/production/windows/vaudionative.dll`), encrypted with AES-256.
The Vercidium EULA (5.1(b)/(c)) does not allow the plain DLL to be published
on its own, so only this encrypted copy is committed.

The release workflow decrypts it with the `VERCIDIUM_DLL_PASSPHRASE` secret,
checks it against `vaudionative.dll.sha256`, and ships it embedded in the
release under `DinurdoJK/dependencies/`.

To update the DLL: re-encrypt with the same passphrase and update the hash.

    gpg --batch --pinentry-mode loopback --passphrase-file <pass> --symmetric \
        --cipher-algo AES256 --output vaudionative.dll.gpg vaudionative.dll
    sha256sum vaudionative.dll
