# Linux studio with GMR on the processor. See "Run with Docker" in README.md.
FROM node:22-bookworm-slim@sha256:c88745c2d38bc82ba20d2bdfdb18423b1d2b8968dbcfc6dbae140044ed14b31e AS node

# Compilers and the system libraries MediaPipe links to.
FROM rust:1.100.1-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d AS tools
COPY --from=node /usr/local/bin/node /usr/local/bin/
COPY --from=node /usr/local/lib/node_modules /usr/local/lib/node_modules
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm \
 && ln -s ../lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx \
 && apt-get update \
 && apt-get install -y --no-install-recommends libegl1 libgles2 \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add wasm32-unknown-unknown \
 && rustup component add clippy rustfmt

# Used by .devcontainer/devcontainer.json, which mounts the repository.
FROM tools AS dev
RUN useradd --create-home --shell /bin/bash dev \
 && mkdir -p /workspaces/ghola/node_modules /workspaces/ghola/target \
 && chown -R dev /workspaces /usr/local/cargo /usr/local/rustup
USER dev
WORKDIR /workspaces/ghola

FROM tools AS build
WORKDIR /src
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
RUN node --experimental-strip-types bootstrap.ts libraries \
 && cargo build --locked --release --features native \
 && npm run compile
# bin holds the program beside its libraries. files is copied to the data volume.
RUN mkdir -p /out/bin /out/files/target/wasm32-unknown-unknown/release /out/files/node_modules/@mediapipe /out/files/node_modules/@ffmpeg-installer \
 && cp target/release/studio target/runtime/*.so* target/runtime/*-LICENSE target/runtime/*-NOTICE /out/bin/ \
 && cp -r target/runtime/share LICENSE.md GNM-LICENSE NOTICES.md /out/bin/ \
 && cp -r next public results.json pilot-neutral.jpg *.npz bootstrap.ts assets.ts package.json /out/files/ \
 && cp target/wasm32-unknown-unknown/release/ghola.wasm /out/files/target/wasm32-unknown-unknown/release/ \
 && cp -r node_modules/fflate /out/files/node_modules/ \
 && cp -r node_modules/@mediapipe/tasks-vision /out/files/node_modules/@mediapipe/ \
 && cp -r node_modules/@ffmpeg-installer/linux-x64 /out/files/node_modules/@ffmpeg-installer/ \
 && cd /out && find bin files -type f -print0 | sort -z | xargs -0 sha256sum | sha256sum > version

FROM node AS studio
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl libegl1 libgles2 \
 && rm -rf /var/lib/apt/lists/* \
 && mkdir /data && chown node /data
COPY --from=build /out /opt/ghola
COPY docker/start.sh /opt/ghola/start.sh
ENV GHOLA_GMR=cpu
USER node
WORKDIR /data
VOLUME /data
CMD ["sh", "/opt/ghola/start.sh"]
