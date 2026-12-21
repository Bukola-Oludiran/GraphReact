# The image a Pi node runs in.
#
# Built from the source under vendor/pi, the model catalogue beside it,
# and from nothing else of Pi's:
#
#   docker build --file crates/graphreact-lab/pi/Dockerfile \
#       --build-context lab=crates/graphreact-lab/pi \
#       --build-context vendored=vendor \
#       --tag grx-lab-pi:fb0fe82 vendor/pi
#
# It is built as Pi's own offline build builds it. Its dependencies are
# installed from its lock file, and no package's install script is run.
# Its model catalogue is not fetched: it is put in place from the one
# revision the source pins by hash, which is vendored beside the source.

# The base, pinned by digest: Node 22.23.5 on Debian bookworm.
ARG NODE=node@sha256:be979e5523c76fa4d5ca4ebd3099078f220aa47ec39c48ad5b5df9314debd6eb

FROM ${NODE} AS build
WORKDIR /src
COPY . .
RUN npm ci --ignore-scripts
COPY --from=vendored pi-model-catalog.json /tmp/pi-model-catalog.json
RUN node packages/ai/scripts/hydrate-model-catalog.ts /tmp/pi-model-catalog.json \
    && npm run build:offline
# What the agent needs to run: its bundle, and the two packages the
# bundle leaves outside itself.
RUN mkdir -p /opt/pi/node_modules/@silvia-odwyer \
    && cp -R packages/coding-agent/dist /opt/pi/dist \
    && cp packages/coding-agent/package.json /opt/pi/package.json \
    && cp -RL node_modules/jiti /opt/pi/node_modules/jiti \
    && cp -RL node_modules/@silvia-odwyer/photon-node /opt/pi/node_modules/@silvia-odwyer/photon-node

FROM ${NODE}
COPY --from=build /opt/pi /opt/pi
COPY --from=lab seed.ts run.mjs pipe.mjs /opt/lab/
LABEL grx-lab.pi.commit="fb0fe823539f6d04850f6e34748c01f01f212e1f"
ENTRYPOINT ["node", "/opt/lab/run.mjs"]
