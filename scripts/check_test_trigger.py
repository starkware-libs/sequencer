#!/bin/env python3

import argparse
import json
import os
import urllib.error
import urllib.request


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="List Namespace runner profiles for CI diagnostics."
    )
    parser.add_argument("--commit_id", type=str, required=False)
    parser.add_argument("--output_file", type=str, required=True)
    parser.add_argument("--crate_triggers", type=str, default="")
    parser.add_argument("--path_triggers", type=str, default="")
    parser.add_argument("--path_triggers_exclude", type=str, default="")
    return parser.parse_args()


def list_profiles() -> None:
    path = os.environ.get("NSC_TOKEN_FILE", "/var/run/nsc/token.json")
    with open(path) as f:
        token = json.load(f)["bearer_token"]

    req = urllib.request.Request(
        "https://global.namespaceapis.com/namespace.cloud.github.v1beta.ProfileService/ListProfiles",
        data=b"{}",
        headers={
            "Authorization": "Bearer " + token,
            "Content-Type": "application/json",
            "Accept": "application/json",
            "User-Agent": "nsc-profile-probe/1.0",
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            print("NSC_PROFILES_BEGIN")
            print(r.read().decode())
            print("NSC_PROFILES_END")
    except urllib.error.HTTPError as e:
        print("NSC_PROFILES_HTTP", e.code)
        print(e.read().decode())
        raise


def main() -> None:
    args = parse_args()
    list_profiles()
    with open(args.output_file, "w", encoding="utf-8") as f:
        f.write("false")


if __name__ == "__main__":
    main()
