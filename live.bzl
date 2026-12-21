"""A test that runs a checker on the repository's live files: `driver`, with `$KIRCHHOFF_ROOT` set to the runfiles'
root, where the files named in `data` stand at their paths in the tree.

With `tree = True` the checker runs on the working tree itself, where it stands, in its root folder: for a check that
reads files of every package, or asks git, which `data` can't give. The root is found by following live.bzl's link
in the runfiles back to the tree. Such a test is tagged `local` and `external`, so that it runs outside the sandbox
and is never taken from the cache: what it reads is not among its inputs."""

def _live_test_impl(ctx):
    script = ctx.actions.declare_file(ctx.label.name + ".sh")
    if ctx.attr.tree:
        ctx.actions.write(
            script,
            "\n".join([
                "#!/bin/sh",
                'driver="$PWD/%s"' % ctx.executable.driver.short_path,
                'root="$(dirname "$(readlink -f %s)")"' % ctx.file._marker.short_path,
                'cd "$root" || exit 2',
                'KIRCHHOFF_ROOT="$root" exec "$driver" "$@"',
                "",
            ]),
            is_executable = True,
        )
    else:
        ctx.actions.write(
            script,
            '#!/bin/sh\nKIRCHHOFF_ROOT="$PWD" exec %s "$@"\n' % ctx.executable.driver.short_path,
            is_executable = True,
        )
    runfiles = ctx.runfiles([ctx.executable.driver, ctx.file._marker] + ctx.files.data)
    runfiles = runfiles.merge(ctx.attr.driver[DefaultInfo].default_runfiles)
    for one in ctx.attr.data:
        runfiles = runfiles.merge(one[DefaultInfo].default_runfiles)
    return [DefaultInfo(executable = script, runfiles = runfiles)]

_live_test = rule(
    implementation = _live_test_impl,
    attrs = {
        "driver": attr.label(executable = True, cfg = "target", mandatory = True),
        "data": attr.label_list(allow_files = True),
        "tree": attr.bool(default = False),
        "_marker": attr.label(default = "//:live.bzl", allow_single_file = True),
    },
    test = True,
)

def live_test(name, tree = False, tags = [], **kwargs):
    """The rule above; with `tree`, tagged `local` and `external` as well."""
    if tree:
        tags = tags + [tag for tag in ["local", "external"] if tag not in tags]
    _live_test(name = name, tree = tree, tags = tags, **kwargs)
