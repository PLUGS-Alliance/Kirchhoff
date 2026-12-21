"""A test that runs a checker on the repository's live files: `driver`, with `$KIRCHHOFF_ROOT` set to the runfiles'
root, where the files named in `data` stand at their paths in the tree."""

def _live_test_impl(ctx):
    script = ctx.actions.declare_file(ctx.label.name + ".sh")
    ctx.actions.write(
        script,
        '#!/bin/sh\nKIRCHHOFF_ROOT="$PWD" exec %s "$@"\n' % ctx.executable.driver.short_path,
        is_executable = True,
    )
    runfiles = ctx.runfiles([ctx.executable.driver] + ctx.files.data)
    runfiles = runfiles.merge(ctx.attr.driver[DefaultInfo].default_runfiles)
    for one in ctx.attr.data:
        runfiles = runfiles.merge(one[DefaultInfo].default_runfiles)
    return [DefaultInfo(executable = script, runfiles = runfiles)]

live_test = rule(
    implementation = _live_test_impl,
    attrs = {
        "driver": attr.label(executable = True, cfg = "target", mandatory = True),
        "data": attr.label_list(allow_files = True),
    },
    test = True,
)
