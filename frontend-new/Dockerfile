# USAGE:
#   BUILD: `podman build --tag soundscape-frontend:latest .`
#   UPLOAD: `podman save --format docker-archive localhost/soundscape-frontend:latest | zstd -T0 -10 | ssh yeti 'cat > /tmp/frontend.tar.zst'`
#   LOAD: `zstd -dc /tmp/frontend.tar.zst | sudo docker load && rm /tmp/frontend.tar.zst`

FROM ghcr.io/static-web-server/static-web-server:2
COPY ./index.html /site/
COPY ./css /site/css
COPY ./js /site/js
COPY ./data /site/data
COPY ./vendor /site/vendor

ENV SERVER_PORT="8787"
ENV SERVER_ROOT="/site"
ENV SERVER_CORS_ALLOW_ORIGINS="https://secret.today"
ENV SERVER_FALLBACK_PAGE="/site/index.html"
ENV SERVER_LOG_FORMAT="pretty"
ENV SERVER_LOG_LEVEL="info"

ENTRYPOINT ["/static-web-server"]

