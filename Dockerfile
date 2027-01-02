# 1. Build the page
FROM node:24-trixie-slim AS frontend
WORKDIR /app
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

# 2. Build the server
FROM rust:1.101-trixie AS backend
WORKDIR /app
COPY backend/Cargo.toml backend/Cargo.lock ./
# Build the libraries with placeholder code, so a code change does not rebuild them.
RUN mkdir src \
    && echo 'fn main() {}' > src/main.rs \
    && touch src/lib.rs \
    && cargo build --release --locked
COPY backend/src ./src
# The copied files can be older than the placeholder build. Without touch,
# Cargo could keep the placeholder program.
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

# 3. The final image: has CA certificates, no shell, and does not run as root
FROM gcr.io/distroless/cc-debian13:nonroot
LABEL org.opencontainers.image.source="https://github.com/dev-dwr/loopscope" \
      org.opencontainers.image.description="Finds PT loops and yield-bearing stablecoin loops on Morpho, and shows their profit after all costs, and their risk" \
      org.opencontainers.image.licenses="MIT"
COPY --from=backend /app/target/release/backend /usr/local/bin/loopscope
COPY --from=frontend /app/dist /srv/static
ENV STATIC_DIR=/srv/static LISTEN_ADDR=0.0.0.0:3000
EXPOSE 3000
CMD ["/usr/local/bin/loopscope"]
