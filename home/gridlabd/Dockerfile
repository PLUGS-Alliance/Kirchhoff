# GridLAB-D 5.3.0, PNNL's release for Linux, the yardstick for the home crate.
# PNNL builds it on Ubuntu 24.04. A host with an older glibc, such as Pop!_OS 22.04, runs it here.
# Build: docker build -t kirchhoff/gridlabd:5.3.0 home/gridlabd
FROM ubuntu:24.04
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl libncurses6 libgomp1 libxerces-c3.2t64 \
 && rm -rf /var/lib/apt/lists/*
RUN curl -sSL -o /tmp/gld.tar.gz https://github.com/gridlab-d/gridlab-d/releases/download/v5.3.0/GridLAB-D-5.3.0-Linux.tar.gz \
 && echo "160cff7ae04ec769ed89e6fa607f10907ff8a7868c22f8b4d6fa1ed2a5c91b6c  /tmp/gld.tar.gz" | sha256sum -c - \
 && mkdir /gld && tar -xzf /tmp/gld.tar.gz -C /gld --strip-components=1 && rm /tmp/gld.tar.gz
ENV PATH=/gld/bin:$PATH GLPATH=/gld/share/gridlabd:/gld/lib/gridlabd
WORKDIR /model
