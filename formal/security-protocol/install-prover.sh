#!/usr/bin/env bash
# Install ProVerif when possible. Fall back to Z3 if ProVerif cannot be built.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
CACHE="${ROOT}/.tools"
mkdir -p "$CACHE"

have() { command -v "$1" >/dev/null 2>&1; }

install_z3() {
  if python3 -c "import z3" >/dev/null 2>&1; then
    return 0
  fi
  if have apt-get; then
    sudo apt-get update -qq
    sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq z3 python3-z3
  fi
  python3 -c "import z3; print('z3', z3.get_version_string())"
}

install_ocaml() {
  if have ocamlc && have ocamlopt; then
    return 0
  fi
  if have apt-get; then
    sudo apt-get update -qq
    sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq ocaml ocaml-interp
  fi
}

build_proverif_from() {
  local archive="$1"
  local work
  work="$(mktemp -d)"
  case "$archive" in
    *.zip) python3 -c "import zipfile,sys; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])" "$archive" "$work" ;;
    *.tar.gz|*.tgz) tar -xzf "$archive" -C "$work" ;;
    *) echo "unknown archive $archive" >&2; return 1 ;;
  esac
  local src
  src="$(find "$work" -maxdepth 2 -type f -name build | head -1 | xargs dirname)"
  if [[ -z "$src" ]]; then
    echo "ProVerif build script not found in $archive" >&2
    return 1
  fi
  chmod +x "$src/build"
  (cd "$src" && ./build)
  install -m 755 "$src/proverif" "$CACHE/proverif"
  export PATH="$CACHE:$PATH"
}

try_download() {
  local url="$1"
  local dest="$2"
  curl -fL --max-time 40 -o "$dest" "$url"
}

if have proverif; then
  echo "ProVerif already on PATH: $(proverif -help | head -1)"
  install_z3 || true
  exit 0
fi

if [[ -x "$CACHE/proverif" ]]; then
  export PATH="$CACHE:$PATH"
  echo "ProVerif already built: $($CACHE/proverif -help | head -1)"
  install_z3 || true
  exit 0
fi

install_ocaml || true
install_z3 || true

if have apt-get; then
  if apt-cache show proverif >/dev/null 2>&1; then
    sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq proverif && exit 0
  fi
fi

if have ocamlc; then
  if try_download "https://proverif.inria.fr/proverif2.05.tar.gz" "$CACHE/proverif2.05.tar.gz" \
    || try_download "https://bblanche.gitlabpages.inria.fr/proverif/proverif2.05.tar.gz" "$CACHE/proverif2.05.tar.gz"; then
    build_proverif_from "$CACHE/proverif2.05.tar.gz" && {
      echo "Built ProVerif from official tarball"
      exit 0
    }
  fi
  if try_download "https://github.com/comeillfoo/proverif_2_05/archive/refs/heads/main.zip" "$CACHE/proverif_2_05.zip"; then
    build_proverif_from "$CACHE/proverif_2_05.zip" && {
      echo "Built ProVerif 2.05 from source mirror"
      exit 0
    }
  fi
fi

if have opam; then
  eval "$(opam env)" || true
  if opam install -y proverif; then
    eval "$(opam env)"
    have proverif && exit 0
  fi
fi

echo "ProVerif unavailable; Z3 fallback will be required" >&2
python3 -c "import z3"
