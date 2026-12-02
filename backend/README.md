# soundscape-backend
`soundscape`'s monolithic backend service, which handles:

- **TTN Link**: Communicates to/from MCU devices on "The Things Network" (TTN) by listening for uplinks from, and publishing downlinks to, TTN's MQTT service. _This enables bidirectional communication with MCU devices via. TTN's LoRaWAN network._
- **HTTP API**: Communicates to/from HTTP frontends using an API conforming to a rigorously defined OpenAPI specification, including a Swagger UI. _This allows any frontend, from websites to apps, to confidently communicate with the backend - OpenAPI publishes a rigorous and well-documented specification, at runtime, of each API endpoint's exact behavior & all underlying schemas; the bundled Swagger UI simultaneously provides a clean, convenient interface for exploring the real, live, API._
- **Database**: Creates, owns, and manages migrations for, a `sqlite` database (file). _This enables data from MCUs to be stored, for later querying by ex. the HTTP API._

A small CLI is also provided to run the backend, as well as to provide a few helpful utilities for sysadmins managing a live backend.

_For now, the backend only works on UNIX-based systems, since other permission models are not currently considered. This is easily rectified, if there is interest._


## Usage
**From Source**:

1. Ensure Rust is installed (https://rust-lang.org/learn/get-started/).
2. Ensure that required environment variables are set locally, ex. via `.cargo/env`. _See `Containerfile` for an overview._
3. Compile & run the backend CLI using `cargo run`:

**Via Container**: 

1. Install `podman` (or similar OCI container builder).
2. Run `podman build --tag soundscape-backend:latest .` in this folder.
3. Use/run as a container.

_Only source & container-based builds are supported._


## Configuration
**Documentation**: Comes in the following flavors.

- **Help Page**: Run the binary, ex. `cargo run -- serve --help`, for an overview of configurable parameters.

**Config**: All _public_ key/value parameters that change the software's behavior can be specified in the following ways:

- **CLI Args**: As CLI args, for instance `backend --port 9000`. See `--help`.
- **Env Vars**: As env vars, for instance `PORT="9000" backend` See `--help` or `Containerfile`.

**Secrets**: All _private_ key/value parameters that change the software's behavior can only be specified as files, under "one file per secret". The path to each secret file a config parameter. _The software will reject the secret file at runtime, and fail to start, unless all of the following are true:_

- **Ownership**: If `user` runs the binary, then the secret file's must be owned by `user:user`, meaning its owner and group must be `user`. _This can be accomplished by running the command `chown user:user /path/to/file`_.
- **Permissions**: The secret file must have permissions set to `400` aka. `-r--------`, meaning it may not be written or executed by any user, and it may only be read by its owner . _This can be accomplished by running the command `chmod 400 /path/to/file`._

## Container Deployment w/Frontend
A sensible approach to full, combined deployment of frontend and backend, might be to use a `docker-compose.yml` file.
Such a file could look like this:
```yml
services:
  backend:
    image: {CONTAINER_REGISTRY}/soundscape-backend:{CONTAINER_TAG}
    command: ["serve", "-vv"]

    volumes:
      - /etc/localtime:/etc/localtime:ro
      - /etc/timezone:/etc/timezone:ro

      - {HOST_DATA_FOLDER}:/data:rw

    environment:
      URL: "..."
      PORT: "..."
      CORS_ALLOWED_ORIGINS: "..."
      SQLITE_URI: "..."
      MQTT_HOST: "..."
      TTN_APP_ID: "..."
      TTN_TENANT_ID: "..."

    secrets:
      - source: ttn_api_key
        target: ttn_api_key
        uid: "65532"
        gid: "65532"
        mode: 0400
      - source: google_api_key
        target: google_api_key
        uid: "65532"
        gid: "65532"
        mode: 0400

    networks:
      # [DEPLOY] You must declare at least one container "network", so that
      #   packets can traverse from this container, through your
      #   infrastructure, over the internet, and to the user.

    # [DEPLOY] You must decide how to connect this request to the internet.
    #   We suggest a TLS-terminating reverse-proxy, since these can handle
    #   several services on one IP, as well as SSL certificate renewal,
    #   load balancing, caching, etc.
    #
    #   For instance, to configure `traefik` w/`docker`, we would add
    #   `deploy.labels` with `traefik`-specific parameters. `traefik`
    #   frequently queries the `docker` daemon for any services marked with
    #   `deploy.labels`, then automagically configure host-based port
    #   forwarding, certificate autorenewal, HTTP->HTTPS redirect, and more.


  frontend:
    image: {CONTAINER_REGISTRY}/soundscape-frontend:{CONTAINER_TAG}

    networks:
      # [DEPLOY] See above.

    # [DEPLOY] See above.
      - mesh_public

secrets:
  # [DEPLOY] You must somehow introduce the secrets defined here to the
  #   container runtime. This can be done by modifying these entries ex.
  #   to point at a file on the host (not recommended), or ex. by
  #   manually running ex. `docker` commands with entries from a dev's
  #   password manager.
  ttn_api_key:
  google_api_key:

networks:
  # [DEPLOY] You need to define at least one container network, so that
  #   end-users can connect to the containers through your infrastructure. Note
  #   that you will almost certainly need to supplement this configuration with
  #   config of other surrounding networking infrastructure, ex. routers,
  #   firewalls, and similar.
  mesh_public:
```

Please see the documentation of your container runtime, ex. `docker`, for more
information.


# License
The license for everything in this folder is `AGPLv3`, per the `LICENSE` file.
If in doubt, `LICENSE` is the single source of truth.

**What does this mean for you**? _(DISCLAIMER: This is not legal advice, I am not a lawyer)_ Approximately speaking, the `AGPLv3` gives you the freedom to use, modify, repair, demand source code for, and/or distribute the software - so long as when you distribute the software (ex. by deploying it as a website), you **extend the same freedoms** to others that you yourself enjoyed!

These _user freedoms_ give you abilities you don't get with most other software, like checking the code to see whether it respects your privacy, running your own copy w/bespoke changes, starting a business that sells access, etc. The only thing you can't do is lock it down, ex. by denying source code to any user who asks, or by making it part of a larger system that denies any of these freedoms as a whole.

**Even if you don't have the skill** to understand or modify the software, these freedoms are relevant for you. For instance, you are free to hire someone to repair a bug, add a feature, or verify that a commercial provider is handling your private information respectfully.
