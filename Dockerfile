# syntax=docker/dockerfile:1.7@sha256:a57df69d0ea827fb7266491f2813635de6f17269be881f696fbfdf2d83dda33e

ARG JAVA_IMAGE=eclipse-temurin:21.0.8_9-jre-jammy@sha256:cddd554e8d69b48b46e8b0c9d1ce72ae5fe8d84819dcdb7131328531e9cc100b
ARG RUST_IMAGE=rust:1.95.0-slim-bookworm@sha256:6f9e63259f12e1e599296f5ecfed2bae46de4af0ee0525dd8b89c046e236d5c5

FROM ${JAVA_IMAGE} AS java
FROM ${RUST_IMAGE}

ARG TLA2TOOLS_SHA256=33de7da9ce1b7fffb9d1c184021178dbb051747be48504e65c584c423721a32e
ARG TLA2TOOLS_TLC_VERSION=2026.07.09.134028
ARG TLA2TOOLS_REVISION_SHORT=227f61b

COPY --from=java /opt/java/openjdk /opt/java/openjdk
ENV JAVA_HOME=/opt/java/openjdk \
    PATH=/opt/java/openjdk/bin:${PATH} \
    TLA2TOOLS_JAR=/work/third_party/tlaplus/1.8.0-227f61b/tla2tools-227f61b.jar

WORKDIR /work
COPY . .

RUN rustup component add --toolchain 1.95.0 clippy rustfmt \
    && echo "${TLA2TOOLS_SHA256}  ${TLA2TOOLS_JAR}" | sha256sum -c - \
    && version_output=$(java -cp "${TLA2TOOLS_JAR}" tlc2.TLC -version 2>&1 || true) \
    && version_line=$(printf '%s\n' "$version_output" | sed -n '/./{p;q;}') \
    && test "$version_line" = \
        "TLC2 Version ${TLA2TOOLS_TLC_VERSION} (rev: ${TLA2TOOLS_REVISION_SHORT})" \
    && cargo fetch --locked

CMD ["scripts/gate.sh", "--artifact-root", "/evidence/stage0"]
