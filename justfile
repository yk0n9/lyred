cl:
    cargo update
    cargo clean

b: cl build

build:
    cargo build --release --locked

run:
    cargo run --release --locked

push msg:
    git commit -m "{{msg}}"
    git push origin main:main
