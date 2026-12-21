"""A test that runs a driver with the built server: `driver SERVER`, both from the runfiles."""

def _pipe_test_impl(ctx):
    script = ctx.actions.declare_file(ctx.label.name + ".sh")
    ctx.actions.write(
        script,
        '#!/bin/sh\nexec %s %s "$@"\n' % (ctx.executable.driver.short_path, ctx.executable.server.short_path),
        is_executable = True,
    )
    runfiles = ctx.runfiles([ctx.executable.driver, ctx.executable.server])
    runfiles = runfiles.merge(ctx.attr.driver[DefaultInfo].default_runfiles)
    runfiles = runfiles.merge(ctx.attr.server[DefaultInfo].default_runfiles)
    return [DefaultInfo(executable = script, runfiles = runfiles)]

pipe_test = rule(
    implementation = _pipe_test_impl,
    attrs = {
        "driver": attr.label(executable = True, cfg = "target", mandatory = True),
        "server": attr.label(executable = True, cfg = "target", mandatory = True),
    },
    test = True,
)
