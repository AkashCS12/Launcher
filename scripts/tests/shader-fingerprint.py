"""Fail when a packaged shader-replace folder differs from the pack the launcher expects."""
import hashlib, pathlib, re, sys, zipfile

repo = pathlib.Path(__file__).resolve().parents[2]
expected = re.search(r'const SHADER_PACK_SHA256: &str = "([0-9a-f]{64})"',
                     (repo / 'launcher/src-tauri/src/pcsetup.rs').read_text()).group(1)
shadow = re.search(r'const SHADOW_OD: &str = "([^"]+)"',
                   (repo / 'launcher/src-tauri/src/pcsetup.rs').read_text()).group(1)
release = re.compile(r'^[0-9a-f]{16}\.(compute|pixel|vertex|mesh)\.(dxil|views|interface|cbvs|srvs|tsrvs|tuavs)$')

with zipfile.ZipFile(sys.argv[1]) as z:
    files = {n[len('shader-replace/'):]: n for n in z.namelist() if n.startswith('shader-replace/') and not n.endswith('/')}
    names = sorted([n for n in files if release.match(n)] + [shadow])
    pack = hashlib.sha256()
    crlf = []
    for name in names:
        data = z.read(files[name])
        if not name.endswith('.dxil') and b'\r' in data:
            crlf.append(name)
        pack.update(name.encode()); pack.update(b'\0'); pack.update(hashlib.sha256(data).digest())
actual = pack.hexdigest()
print(f'shader pack {actual} ({len(names)} files), launcher expects {expected}')
if crlf:
    sys.exit(f'{len(crlf)} shader sidecars have CRLF line endings, e.g. {crlf[0]}')
if actual != expected:
    sys.exit('Packaged shader-replace does not match SHADER_PACK_SHA256 in pcsetup.rs')
