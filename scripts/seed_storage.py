"""Retention of fresh, isolated ranking copies after a successful experiment.

Never hard-link writable test data. Preserve changed/linked copies. The journal
contains the canonical input/hash needed to restore removed identical copies.
"""
import hashlib
import json
from pathlib import Path


def digest(path):
    h = hashlib.sha256()
    with Path(path).open('rb') as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b''):
            h.update(block)
    return h.hexdigest()


def linked(path, root):
    path = Path(path).absolute()
    while path != root:
        if path.is_symlink() or path.is_junction():
            return True
        if path.parent == path:
            return True
        path = path.parent
    return False


def prune_identical_ranking_copies(seed, copies, scope):
    """Only freshly generated isolated configuration copies in this output.

    Call only after successful comparisons. An existing journal is never replaced.
    This function deliberately does not clean historical configurations.
    """
    scope = Path(scope).resolve(strict=True)
    seed = Path(seed).resolve(strict=True)
    if seed.is_relative_to(scope):
        raise ValueError('Canonical seed must be outside temporary output')
    seed_before = seed.stat()
    expected = digest(seed)
    rows = []
    for supplied in copies:
        copy = Path(supplied).absolute()
        if '..' in copy.parts or not copy.is_relative_to(scope) or copy.name != 'TARanking.sav':
            raise ValueError('Copy outside isolated ranking scope')
        if linked(copy, scope):
            rows.append(dict(path=str(copy), action='keep_linked'))
            continue
        before = copy.stat()
        actual = digest(copy)
        after = copy.stat()
        unchanged = (before.st_size, before.st_mtime_ns) == (after.st_size, after.st_mtime_ns)
        eligible = unchanged and before.st_nlink == 1 and actual == expected
        rows.append(dict(path=str(copy), canonical=str(seed), sha256=actual,
                         bytes=before.st_size, category='C' if eligible else 'E',
                         action='remove_identical' if eligible else 'keep_changed_or_linked'))
    seed_after = seed.stat()
    if (seed_before.st_size, seed_before.st_mtime_ns) != (seed_after.st_size, seed_after.st_mtime_ns):
        raise RuntimeError('Canonical seed changed; nothing removed')
    # Persist restoration recipe before deleting any freshly generated copy.
    with (scope / 'ranking-copy-retention.json').open('x', encoding='utf-8') as stream:
        json.dump(dict(canonical=str(seed), sha256=expected, copies=rows), stream, indent=2)
    for row in rows:
        if row['action'] == 'remove_identical':
            copy = Path(row['path'])
            if linked(copy, scope) or digest(copy) != expected or copy.stat().st_nlink != 1:
                raise RuntimeError('Ranking copy changed after classification; stop')
            copy.unlink()
    return rows
