#!/usr/bin/env python3
"""
Python wrapper to deploy echonet via Kustomize.

- packages echonet source into a configmap-friendly bundle
- copies `echonet/echonet_config.json` into `echonet/k8s/echonet/generated/echonet_config.json`
- `kubectl apply -k` on the kustomize dir

Secrets must be applied separately (once):
  kubectl apply -f echonet/k8s/echonet/secret.yaml

Use argument `-x` to delete existing resources first (kubectl delete -k).
"""

from __future__ import annotations

import argparse
import base64
import logging
import shlex
import shutil
import subprocess
import tarfile
import time
import urllib.error
import urllib.request
from http import HTTPStatus
from pathlib import Path

from constants import (
    DEFAULT_SEQUENCER_LAYOUT,
    ECHONET_CONFIG_FILENAME,
    SEQUENCER_LAYOUTS,
    SequencerLayoutName,
)
from helpers import read_json_object

logger = logging.getLogger("deploy_echonet")


def is_ok(code: object) -> bool:
    return HTTPStatus.OK <= int(code) < HTTPStatus.MULTIPLE_CHOICES


def _check_prereqs() -> None:
    """Ensure required CLIs and (best-effort) auth are in place."""
    if shutil.which("kubectl") is None:
        logger.error("`kubectl` not found on PATH. Please install kubectl and try again.")
        raise SystemExit(1)


def _check_gcloud_auth() -> None:
    """
    Check that gcloud has an active authenticated account.
    """
    if shutil.which("gcloud") is None:
        logger.info("`gcloud` not found on PATH; skipping gcloud auth check.")
        return

    proc = subprocess.run(
        ["gcloud", "auth", "list", "--filter=status:ACTIVE", "--format=value(account)"],
        check=False,
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        stderr = (proc.stderr or "").strip()
        logger.error(
            f"Failed to verify gcloud auth (exit {proc.returncode}): {stderr or '<no stderr>'}"
        )
        logger.error("Try running: gcloud auth login")
        raise SystemExit(1)

    active = (proc.stdout or "").strip()
    if not active:
        logger.error("No active gcloud account found. Try running: gcloud auth login")
        raise SystemExit(1)

    logger.info(f"Using gcloud account: {active}")


def _run(cmd: list[str], **kwargs) -> None:
    """Run a command, echoing it first."""
    logger.info(f"Running: {shlex.join(cmd)}")
    subprocess.run(cmd, check=True, **kwargs)


def _should_exclude(rel_posix: str) -> bool:
    parts = rel_posix.split("/")
    if any(
        p in {"__pycache__", ".pytest_cache", ".mypy_cache", ".ruff_cache", ".git", ".venv"}
        for p in parts
    ):
        return True
    if rel_posix.endswith((".pyc", ".pyo")):
        return True
    if parts and parts[0] == "k8s":
        return True
    return False


# TODO(Ron): Investigate and consider other solutions such as PyInstaller
def _build_source_bundle(echonet_dir: Path, out_path: Path) -> None:
    """
    Create a base64-encoded gzipped tarball containing the *directory tree* rooted at
    `echonet_dir`, with archive paths prefixed by `echonet/` to preserve imports.
    """
    out_path.parent.mkdir(parents=True, exist_ok=True)

    tmp_tgz = out_path.with_suffix(".tgz.tmp")
    tmp_b64 = out_path.with_suffix(out_path.suffix + ".tmp")
    for p in (tmp_tgz, tmp_b64):
        p.unlink(missing_ok=True)

    base_prefix = Path(echonet_dir.name)  # "echonet"

    def _tar_filter(ti: tarfile.TarInfo) -> tarfile.TarInfo:
        ti.uid = 0
        ti.gid = 0
        ti.uname = ""
        ti.gname = ""
        ti.mtime = 0
        return ti

    with tarfile.open(tmp_tgz, "w:gz") as tf:
        root_ti = tarfile.TarInfo(str(base_prefix))
        root_ti.type = tarfile.DIRTYPE
        root_ti.mode = 0o755
        tf.addfile(_tar_filter(root_ti))

        for p in sorted(echonet_dir.rglob("*")):
            rel = p.relative_to(echonet_dir)
            rel_posix = rel.as_posix()
            if _should_exclude(rel_posix):
                continue
            arcname = (base_prefix / rel).as_posix()
            # Preserve symlinks as symlinks; otherwise add file/dir contents.
            tf.add(str(p), arcname=arcname, recursive=False, filter=_tar_filter)

    # Encode as base64 text for ConfigMap embedding.
    with open(tmp_tgz, "rb") as f_in, open(tmp_b64, "wb") as f_out:
        # Wrap lines to keep manifests readable/debuggable; decoder tolerates newlines.
        f_out.write(base64.encodebytes(f_in.read()))

    tmp_tgz.unlink()
    tmp_b64.replace(out_path)
    size_kb = out_path.stat().st_size / 1024.0
    logger.info(f"Built source bundle: {out_path} ({size_kb:.1f} KiB, base64)")


def _namespace_args(namespace: str | None) -> list[str]:
    return ["-n", namespace] if namespace else []


def _probe_http_ok(url: str, timeout_seconds: float = 1.0) -> bool:
    try:
        with urllib.request.urlopen(url, timeout=timeout_seconds) as resp:
            return is_ok(getattr(resp, "status", 0))
    except urllib.error.HTTPError as e:
        return is_ok(getattr(e, "code", 0))
    except Exception:
        return False


def _find_local_block_hash_cli(repo_root: Path) -> Path | None:
    candidates = [
        repo_root / "target" / "debug" / "starknet_committer_and_os_cli",
        repo_root / "target" / "release" / "starknet_committer_and_os_cli",
    ]
    return next((c for c in candidates if c.exists()), None)


def _get_echonet_pod_name(namespace_args: list[str]) -> str:
    proc = subprocess.run(
        [
            "kubectl",
            *namespace_args,
            "get",
            "pods",
            "-l",
            "app=echonet,role=flask",
            "-o",
            "jsonpath={.items[0].metadata.name}",
        ],
        check=False,
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"Failed to query echonet pod name (exit {proc.returncode}): {proc.stderr.strip()}"
        )
    pod_name = proc.stdout.strip()
    if not pod_name:
        raise RuntimeError("No echonet pod found for label selector app=echonet,role=flask.")
    return pod_name


def _install_block_hash_cli_into_pod(
    namespace_args: list[str], local_binary: Path, remote_binary: str
) -> None:
    deadline = time.time() + 90.0
    while time.time() <= deadline:
        try:
            pod_name = _get_echonet_pod_name(namespace_args)
            kube = ["kubectl", *namespace_args]
            pod_exec = [*kube, "exec", pod_name, "-c", "echonet", "--"]
            subprocess.run(
                [*pod_exec, "mkdir", "-p", str(Path(remote_binary).parent)],
                check=True,
                capture_output=True,
            )
            subprocess.run(
                [*kube, "cp", str(local_binary), f"{pod_name}:{remote_binary}", "-c", "echonet"],
                check=True,
                capture_output=True,
            )
            subprocess.run(
                [*pod_exec, "chmod", "+x", remote_binary], check=True, capture_output=True
            )
            logger.info(f"Installed block-hash CLI: {local_binary} -> {pod_name}:{remote_binary}")
            return
        except (RuntimeError, subprocess.CalledProcessError):
            time.sleep(1.0)
    raise RuntimeError("Timed out waiting for echonet pod before copying block-hash CLI.")


def _scale_down_existing_echonet_deployments(namespace_args: list[str]) -> None:
    proc = subprocess.run(
        [
            "kubectl",
            *namespace_args,
            "get",
            "deployments",
            "-l",
            "app.kubernetes.io/name=echonet",
            "-o",
            "jsonpath={.items[*].metadata.name}",
        ],
        check=False,
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        logger.warning(
            f"Failed to list echonet deployments (exit {proc.returncode}): "
            f"{proc.stderr.strip() or '<no stderr>'}; skipping pre-scale-down."
        )
        return

    deployment_names = proc.stdout.split()
    if not deployment_names:
        logger.info("No existing echonet deployments to scale down.")
        return

    for deployment_name in deployment_names:
        logger.info(f"Scaling down deployment/{deployment_name} to 0 replicas...")
        _run(["kubectl", *namespace_args, "scale", "deployment", deployment_name, "--replicas=0"])
        logger.info(f"Waiting for rollout status deployment/{deployment_name}...")
        _run(["kubectl", *namespace_args, "rollout", "status", f"deployment/{deployment_name}"])


def _scale_down_sequencer_workloads(namespace_args: list[str]) -> None:
    """Scale the sequencer workloads of every layout to 0, so a layout switch stops the old one."""
    proc = subprocess.run(
        [
            "kubectl",
            *namespace_args,
            "get",
            "statefulsets,deployments",
            "-o",
            'jsonpath={range .items[*]}{.kind}/{.metadata.name}{"\\n"}{end}',
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    existing_workloads = {workload.lower() for workload in proc.stdout.split()}
    # Each namespace holds one layout's workloads, and `kubectl scale` fails on a missing one.
    sequencer_workloads = [
        f"{kind}/{name}"
        for layout in SEQUENCER_LAYOUTS.values()
        for kind, name in layout.workloads
        if f"{kind}/{name}" in existing_workloads
    ]
    if not sequencer_workloads:
        logger.info("No sequencer workloads to scale down.")
        return

    logger.info(f"Scaling down {', '.join(sequencer_workloads)} to 0 replicas...")
    _run(["kubectl", *namespace_args, "scale", *sequencer_workloads, "--replicas=0"])
    for workload in sequencer_workloads:
        logger.info(f"Waiting for rollout status {workload}...")
        _run(["kubectl", *namespace_args, "rollout", "status", workload])


def _copy_generated_config(config_in_repo: Path, generated_path: Path) -> SequencerLayoutName:
    """
    Copy the non-secret echonet config JSON into the kustomize generated/ directory.

    This file is consumed by the kustomize configMapGenerator (`echonet-config`),
    then copied into the echonet PVC at /data/echonet/echonet_config.json by an initContainer.
    Returns the config's sequencer layout.
    """
    generated_path.parent.mkdir(parents=True, exist_ok=True)
    data = read_json_object(config_in_repo)
    if "start_block" not in data:
        raise ValueError("Missing required key: start_block")

    if int(data["start_block"]) == 0:
        logger.error(
            f"Refusing to deploy: start_block is 0 in {config_in_repo}. "
            "Set a non-zero start_block and re-run."
        )
        raise SystemExit(1)

    # Reject an unknown layout before anything is torn down; echonet itself would crash on it.
    layout = SequencerLayoutName(data.get("sequencer_layout", DEFAULT_SEQUENCER_LAYOUT))

    shutil.copyfile(config_in_repo, generated_path)
    logger.info(f"Copied config file: {config_in_repo} -> {generated_path}")
    return layout


def main(argv: list[str] | None = None) -> int:
    logging.basicConfig(level=logging.INFO, format="[deploy] %(levelname)s: %(message)s")

    _check_prereqs()
    _check_gcloud_auth()

    parser = argparse.ArgumentParser(description="Deploy echonet via kubectl + kustomize.")
    parser.add_argument(
        "-x",
        dest="delete_first",
        action="store_true",
        help="Delete existing resources first (kubectl delete -k).",
    )
    parser.add_argument(
        "-n",
        "--namespace",
        default=None,
        help="Kubernetes namespace (default: current context namespace).",
    )
    parser.add_argument(
        "--port-forward",
        action="store_true",
        help="After rollout, run `kubectl port-forward svc/echonet` and keep it in the foreground.",
    )
    parser.add_argument(
        "--port-forward-local-port",
        type=int,
        default=18080,
        help="Local port for --port-forward (default: 18080).",
    )
    parser.add_argument(
        "--block-hash-cli-binary",
        default="auto",
        help=(
            "Local path to starknet_committer_and_os_cli to copy into the echonet pod. "
            "Use 'auto' (default) to detect at target/debug or target/release, or 'skip' to disable."
        ),
    )
    args = parser.parse_args(argv)

    # Paths
    script_dir = Path(__file__).resolve().parent
    repo_root = script_dir.parent

    kustomize_dir = script_dir / "k8s" / "echonet"

    if not kustomize_dir.is_dir():
        logger.error(f"Kustomize directory not found at {kustomize_dir}")
        return 1

    # Build a configmap-friendly bundle of the echonet/ tree so imports work in the pod.
    generated_dir = kustomize_dir / "generated"
    bundle_path = generated_dir / "echonet-src.tgz.b64"
    _build_source_bundle(echonet_dir=script_dir, out_path=bundle_path)

    # Write non-secret echonet config file into generated/ so kustomize can build the configmap.
    config_in_repo = script_dir / ECHONET_CONFIG_FILENAME
    generated_config_path = generated_dir / ECHONET_CONFIG_FILENAME
    layout = _copy_generated_config(
        config_in_repo=config_in_repo, generated_path=generated_config_path
    )
    # The hybrid overlay builds on kustomize_dir, so generated/ stays there.
    apply_dir = (
        script_dir / "k8s" / "echonet-hybrid"
        if layout == SequencerLayoutName.HYBRID
        else kustomize_dir
    )

    namespace_args = _namespace_args(args.namespace)

    if args.delete_first:
        logger.info("Deleting existing resources...")
        _run(["kubectl", *namespace_args, "delete", "-k", str(apply_dir), "--ignore-not-found"])

    # Scale existing echonet deployments to 0 so a stale one doesn't hold the
    # PVC while the new pod tries to attach it.
    _scale_down_existing_echonet_deployments(namespace_args)

    # Ensure the sequencer is scaled down before deploying/updating echonet.
    _scale_down_sequencer_workloads(namespace_args)

    # Apply manifests
    logger.info(f"Applying manifests from {apply_dir}...")
    _run(["kubectl", *namespace_args, "apply", "-k", str(apply_dir)])

    local_block_hash_cli: Path | None = None
    if args.block_hash_cli_binary == "skip":
        logger.info("Skipping block-hash CLI copy into pod (--block-hash-cli-binary=skip).")
    elif args.block_hash_cli_binary == "auto":
        local_block_hash_cli = _find_local_block_hash_cli(repo_root)
        if not local_block_hash_cli:
            logger.warning(
                "No local block-hash CLI found under target/debug or target/release; "
                "echonet may fail commitment calculation until the binary is available in the pod."
            )
    else:
        local_block_hash_cli = Path(args.block_hash_cli_binary).expanduser().resolve()
        if not local_block_hash_cli.exists():
            raise FileNotFoundError(
                f"--block-hash-cli-binary points to a missing file: {local_block_hash_cli}"
            )

    if local_block_hash_cli:
        _install_block_hash_cli_into_pod(
            namespace_args, local_block_hash_cli, "/data/echonet/bin/starknet_committer_and_os_cli"
        )

    # Wait for rollout to complete.
    logger.info("Waiting for rollout status deployment/echonet...")
    _run(["kubectl", *namespace_args, "rollout", "status", "deployment/echonet"])

    if args.port_forward:
        local_port = args.port_forward_local_port

        json_url = f"http://127.0.0.1:{local_port}/echonet/report"
        ui_url = f"http://127.0.0.1:{local_port}/echonet/report/ui"

        cmd = [
            "kubectl",
            *namespace_args,
            "port-forward",
            "svc/echonet",
            f"{local_port}:80",
        ]
        logger.debug(f"Starting port-forward: {shlex.join(cmd)}")

        deadline = time.time() + 90.0
        proc = None
        try:
            while time.time() <= deadline:
                if proc is None or proc.poll() is not None:
                    proc = subprocess.Popen(
                        cmd,
                        stdout=subprocess.DEVNULL,
                        stderr=subprocess.DEVNULL,
                    )
                    time.sleep(0.25)
                    continue

                if _probe_http_ok(json_url, timeout_seconds=1.0):
                    logger.info(f"Open: {ui_url}")
                    proc.wait()
                    return 0

                time.sleep(0.5)

            raise RuntimeError(f"Timed out waiting for echonet HTTP to become ready: {json_url}")
        except KeyboardInterrupt:
            logger.info("Stopping port-forward...")
            return 0
        finally:
            if proc is not None and proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=5)
                except Exception:
                    proc.kill()

    logger.info("Done.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
