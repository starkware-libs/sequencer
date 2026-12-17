window.BENCHMARK_DATA = {
  "lastUpdate": 1797499451389,
  "repoUrl": "https://github.com/starkware-libs/sequencer",
  "entries": {
    "Benchmark": [
      {
        "commit": {
          "author": {
            "email": "asaf@starkware.co",
            "name": "Asaf Merschon",
            "username": "asaf-sw"
          },
          "committer": {
            "email": "asaf@starkware.co",
            "name": "Asaf Merschon",
            "username": "asaf-sw"
          },
          "distinct": true,
          "id": "909a814f410a687a9ed58e233900aeda92357476",
          "message": "release: bump workspace version to 0.20.0-rc.0\n\nCo-Authored-By: Claude Opus 5 (1M context) <noreply@anthropic.com>",
          "timestamp": "2026-08-25T07:52:07+03:00",
          "tree_id": "4251a9fd6369afd05ad6488dbca6b19810c5fa9a",
          "url": "https://github.com/starkware-libs/sequencer/commit/909a814f410a687a9ed58e233900aeda92357476"
        },
        "date": 1787634350725,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 898.19255101,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1542.61274041,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "97383386+yoavGrs@users.noreply.github.com",
            "name": "yoavGrs",
            "username": "yoavGrs"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "1f58ab3d941117992210b2ab33befdb674b824a3",
          "message": "apollo_committer,starknet_committer: add commitment infos lower bound and batched updates (#15022)",
          "timestamp": "2026-08-25T14:38:58Z",
          "tree_id": "4cf5a2f77a20beb2e1283052ba4cffe08df08c34",
          "url": "https://github.com/starkware-libs/sequencer/commit/1f58ab3d941117992210b2ab33befdb674b824a3"
        },
        "date": 1787669638199,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 885.75357097,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1447.4568641800001,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "itamar@starkware.co",
            "name": "itamar-starkware",
            "username": "itamar-starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "87131f62de7425183f8cfa23737520227721f444",
          "message": "starknet_committer,apollo_storage,apollo_batcher: add version field to compressed commitment infos (#15031)",
          "timestamp": "2026-08-26T08:21:50Z",
          "tree_id": "5a2586d733988d1f39a134c402e827339696a89f",
          "url": "https://github.com/starkware-libs/sequencer/commit/87131f62de7425183f8cfa23737520227721f444"
        },
        "date": 1787733738670,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 890.93660213,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1414.84014438,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "97383386+yoavGrs@users.noreply.github.com",
            "name": "yoavGrs",
            "username": "yoavGrs"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "4b46b703cd47ddc41e40d3d803dde041c022d240",
          "message": "apollo_committer,starknet_committer: compress commitment infos once and store the compressed payload (#15032)",
          "timestamp": "2026-08-26T10:15:59Z",
          "tree_id": "1630d10ea2e128adbade2de9219a9ee0b2ff2fe6",
          "url": "https://github.com/starkware-libs/sequencer/commit/4b46b703cd47ddc41e40d3d803dde041c022d240"
        },
        "date": 1787740691065,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 933.06071405,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1412.61764182,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "asaf@starkware.co",
            "name": "asaf-sw",
            "username": "asaf-sw"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "4e8046138c4f3ef721ede1dd87cb12f8ee078c61",
          "message": "apollo_versioned_constants,apollo_consensus_orchestrator: version the L2 gas price multiplier (#15051)\n\nMAX_GAS_PRICE_MULTIPLIER was a private constant in fee_market, so the ceiling it\nsets could not move with the Starknet version. It becomes\nVersionedConstants::max_gas_price_multiplier, stated explicitly by every\nversion's resource as 10, which is the value it already had.\n\nPricing is unchanged: the 0.14.0 through 0.14.4 resources all carry the same 10\nthey compiled in before. The compile-time assert that the multiplier is above\none becomes max_gas_price_multiplier_is_above_one_in_every_version, a test that\nchecks the invariant for every version.\n\nMerging forward to main: main carries\norchestrator_versioned_constants_0_14_5.json, which this branch cannot touch,\nsince that file does not exist on the main-v0.14.4 lineage. The merge must add\n\"max_gas_price_multiplier\": 10 to it. Nothing conflicts textually, but the step\nis mandatory: without the key, serde_json::from_str on that resource fails and\nthe first VersionedConstants::latest_constants() call panics, since V0_14_5 is\nLATEST on main. Two tests on main catch the omission:\nmax_gas_price_multiplier_is_above_one_in_every_version, which deserializes every\nversion's resource, and test_vc_diffs_regression, which diffs the raw JSON of\nconsecutive versions, so a 0_14_5 without the key turns the empty\n0.14.4_0.14.5.txt into \"- /max_gas_price_multiplier\".\n\nCo-authored-by: Claude Opus 5 (1M context) <noreply@anthropic.com>",
          "timestamp": "2026-08-30T06:07:07Z",
          "tree_id": "b5fcd20dc2e58b0c14349870a14f7f3980a98820",
          "url": "https://github.com/starkware-libs/sequencer/commit/4e8046138c4f3ef721ede1dd87cb12f8ee078c61"
        },
        "date": 1788071283151,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 835.35711259,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1281.36917251,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "einat@starkware.co",
            "name": "einat-starkware",
            "username": "einat-starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "7d512231a47c2074e54e7320fa99ff9c3480a829",
          "message": "starknet_api: add proof facts version V2 (#15013)\n\nAdds the PROOF_VERSION_V2 marker ('PROOF2', 0x50524f4f4632) and\nProofVersion::V2, so proof facts carrying it parse and round-trip.\n\nPurely additive: no protocol version allows V2 yet (allowed_proof_versions\nis unchanged), the OS still asserts V1, and the proof verifier rejects V2\nup front to keep its match exhaustive. Both placeholder spots carry a\nTODO(Einat) pointing at what to change once the OS and the V2 circuit are\nwired up, which the rest of the stack does.\n\nCo-authored-by: Claude Opus 5 (1M context) <noreply@anthropic.com>",
          "timestamp": "2026-08-30T08:31:18Z",
          "tree_id": "52de1faecb0795554576e08cb078b9412302b557",
          "url": "https://github.com/starkware-libs/sequencer/commit/7d512231a47c2074e54e7320fa99ff9c3480a829"
        },
        "date": 1788080398298,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 811.4074406,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1316.6301643499999,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "97383386+yoavGrs@users.noreply.github.com",
            "name": "yoavGrs",
            "username": "yoavGrs"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "01360393c6b431cdc1d57480aee6c983afa59248",
          "message": "apollo_committer,starknet_committer: forward stored compressed commitment infos on historical replay (#15070)",
          "timestamp": "2026-08-30T09:24:18Z",
          "tree_id": "ac853e59b67db308fe8e8a5d375ccc549302551e",
          "url": "https://github.com/starkware-libs/sequencer/commit/01360393c6b431cdc1d57480aee6c983afa59248"
        },
        "date": 1788082741005,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 901.778741,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1277.15059816,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "97383386+yoavGrs@users.noreply.github.com",
            "name": "yoavGrs",
            "username": "yoavGrs"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "532f51d1fd18a88c34aac1b58f1b2b0421ec9f15",
          "message": "apollo_committer,starknet_committer: avoid cloning compressed commitment infos on every block commit (#15077)",
          "timestamp": "2026-08-31T08:42:52Z",
          "tree_id": "52fd36b6fecc546f7f674af219eb7644e05da9a6",
          "url": "https://github.com/starkware-libs/sequencer/commit/532f51d1fd18a88c34aac1b58f1b2b0421ec9f15"
        },
        "date": 1788168336890,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 940.07315016,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1414.38605476,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "einat@starkware.co",
            "name": "einat-starkware",
            "username": "einat-starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "c52d575ea25784405e81b8e9320cd239b1d7cb15",
          "message": "workspace,apollo_starknet_os_program,blockifier,starknet_proof_verifier: switch to proof version V2 (#15014)\n\nReplaces proof version V1 with V2 for client-side proving.\n\n- Cairo OS: PROOF_VERSION_V1 -> PROOF_VERSION_V2 ('PROOF2'), asserted by\n  check_proof_facts. Only the `os` program hash changes.\n- starknet_os: Const::ProofVersionV1 -> Const::ProofVersionV2.\n- blockifier: allowed_proof_versions for 0.14.4 becomes [V2].\n- starknet_proof_verifier: pins privacy-circuit-verify and privacy-prove to\n  starkware-libs/proving, dispatches V2 to the V2 circuit, and rejects V0\n  and V1. try_into_proof_facts stamps V2.\n- Regenerates the program hash, proof fixtures and derived test fixtures.\n\nCo-authored-by: Claude Opus 5 (1M context) <noreply@anthropic.com>",
          "timestamp": "2026-09-01T09:36:47Z",
          "tree_id": "b590977f42c7de2b6c47eb07cb9edd504499a114",
          "url": "https://github.com/starkware-libs/sequencer/commit/c52d575ea25784405e81b8e9320cd239b1d7cb15"
        },
        "date": 1788257132537,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 923.1492602100001,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1509.3789061500001,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "avi.cohen@starkware.co",
            "name": "Avi Cohen",
            "username": "avi-starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "d202a9c1c4f90233ac8bfbc4d6b827a7694950bb",
          "message": "starknet_api,apollo_rpc_execution,blockifier_reexecution: move execution consts to starknet_api (#14783)\n\nblockifier_reexecution's only use of apollo_rpc_execution was three constants,\ndragging apollo_storage/apollo_infra/libmdbx into the starknet_transaction_prover\nbinary's dependency graph through an otherwise-unnecessary edge. Move\nDEPRECATED_CONTRACT_SIERRA_SIZE and the fee token address statics to starknet_api\nand have apollo_rpc_execution re-export them, so blockifier_reexecution can drop\nthe dependency entirely.\n\nSevering that edge also removes starknet_transaction_prover's only path to\napollo_infra, the sole crate enabling tracing-subscriber's \"json\" feature. The\nprover's main.rs calls fmt::layer().json() but declared only \"env-filter\", so it\nhad been compiling on a feature it never asked for; it now requests \"json\"\nitself.",
          "timestamp": "2026-09-14T19:09:22Z",
          "tree_id": "74c46107efbab3fc6dae2e17000f7f8ad7c3e89c",
          "url": "https://github.com/starkware-libs/sequencer/commit/d202a9c1c4f90233ac8bfbc4d6b827a7694950bb"
        },
        "date": 1789415805638,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 977.24881,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1522.6845512300001,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "einat@starkware.co",
            "name": "einat-starkware",
            "username": "einat-starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "f971cfda4799ddfd3284c618562020951034512f",
          "message": "workspace,apollo_starknet_os_program,blockifier,starknet_proof_verifier: accept V1 and V2 proofs (#15120)\n\nMakes the verifier, the OS and the blockifier accept proof version V1 alongside\nV2, so proofs from the previously deployed prover stay valid while V2 rolls out.\nThe in-repo transaction prover is unchanged and keeps producing V2 only.\n\n- Workspace: restores privacy-circuit-verify from proving-utils as the -v1\n  dependency, next to -v2 from proving. Purely additive: no shared dependency\n  changes version.\n- starknet_proof_verifier: verify_proof dispatches V1 to the V1 circuit and V2\n  to the V2 circuit; V0 stays rejected. try_into_proof_facts still stamps V2,\n  the only version built here.\n- Cairo OS: check_proof_facts accepts PROOF_VERSION_V1 or PROOF_VERSION_V2.\n  Only the `os` program hash changes; regenerated.\n- starknet_os: restores Const::ProofVersionV1.\n- blockifier: allowed_proof_versions for 0.14.4 becomes [V1, V2].\n\nCo-authored-by: Claude Opus 5 (1M context) <noreply@anthropic.com>",
          "timestamp": "2026-09-15T06:30:09Z",
          "tree_id": "21ea940d5aff2b076deafe84987c2aa5669fcb96",
          "url": "https://github.com/starkware-libs/sequencer/commit/f971cfda4799ddfd3284c618562020951034512f"
        },
        "date": 1789455470384,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 971.8617271,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1383.27107783,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "avi.cohen@starkware.co",
            "name": "Avi Cohen",
            "username": "avi-starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "95286058d0fb08e445d231bcb6cc4a89743ed5be",
          "message": "apollo_rpc_types,apollo_rpc,apollo_gateway_types: extract rpc error types into apollo_rpc_types (#14784)\n\napollo_gateway_types only needed apollo_rpc for its JSON-RPC error constants,\nwhich dragged apollo_storage, blockifier, and jsonrpsee-server into\napollo_http_server and apollo_mempool_p2p through a component that has no\nother use for them. Extract the error module verbatim into a new\napollo_rpc_types crate depending only on jsonrpsee-types, and have\napollo_gateway_types depend on that instead. apollo_rpc re-exports the module\nso its own internal paths stay unchanged.",
          "timestamp": "2026-09-15T15:45:23Z",
          "tree_id": "9898e566851c1c82b68ab13a9d52ba3b467eaf9e",
          "url": "https://github.com/starkware-libs/sequencer/commit/95286058d0fb08e445d231bcb6cc4a89743ed5be"
        },
        "date": 1789488583533,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 913.32494288,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1360.3439101600002,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "avi.cohen@starkware.co",
            "name": "Avi Cohen",
            "username": "avi-starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "7a3a2d4bd7e902ea4ab871a674a0ac0de99d3b38",
          "message": "apollo_config,apollo_starknet_client,apollo_central_sync_config: move RetryConfig to apollo_config (#14785)\n\napollo_central_sync_config's only use of apollo_starknet_client was RetryConfig,\ndragging the reqwest(blocking)/tokio-full/cairo-class-parsing chain into the\nconfig crate stack through an edge that only needed a plain value type. Move\nRetryConfig into apollo_config next to the other small reusable config value\ntypes, and have apollo_starknet_client re-export it so its own executor and\ncall sites stay unchanged.",
          "timestamp": "2026-09-16T07:51:56Z",
          "tree_id": "2e8c5ff44f40029f40ec1bdc428b5ccfc8a855c7",
          "url": "https://github.com/starkware-libs/sequencer/commit/7a3a2d4bd7e902ea4ab871a674a0ac0de99d3b38"
        },
        "date": 1789547170638,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 965.98617855,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1482.39089012,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "78365039+Yoni-Starkware@users.noreply.github.com",
            "name": "Yoni",
            "username": "Yoni-Starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "e6bd04ea721d6a9676a1e7ab93a28b4b87e47f44",
          "message": "apollo_compile_to_casm,apollo_sierra_compilation_config: add a bundled libfunc list option (#15133)\n\nReplace `audited_libfuncs_only: bool` with `allowed_libfuncs_list`: \"audited\", \"all\", or \"bundled\"\n— the list in `apollo_compile_to_casm/resources/allowed_libfuncs.json`, shipped in the runtime\nimage next to the config schema and resolved at startup.\n\nCo-authored-by: Claude Opus 5 (1M context) <noreply@anthropic.com>",
          "timestamp": "2026-09-16T11:45:43Z",
          "tree_id": "9935f16cd58b806af654cd12beac99f09cca8210",
          "url": "https://github.com/starkware-libs/sequencer/commit/e6bd04ea721d6a9676a1e7ab93a28b4b87e47f44"
        },
        "date": 1789560190710,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 957.78010205,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1527.40842525,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "78365039+Yoni-Starkware@users.noreply.github.com",
            "name": "Yoni",
            "username": "Yoni-Starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "9cf4dd8589fe2eaac6326bb1b08c4f4d24b98837",
          "message": "workspace: upgrade cairo compiler to v2.19.5 (#15143)\n\nBumps the Rust cairo-lang-* crates and the Sierra compiler binary\nversion from 2.19.4 to 2.19.5. The bump moves the Sierra version\nfrom 1.9.3 to 1.9.4, cascading into Cairo1 class hashes and their\ndownstream fixtures: starknet_os_flow_tests fuzz-deployment addresses\nand hint-coverage fixtures, the proof-flow genesis global root and\nSTRK fee-token address, and the cende blob regression (operator and\nfee-token addresses, chain_info/preconfirmed_block).\n\nThe 2.19.5 class-hash changes alter the cende blobs, so the regression\nnow compares against a freshly uploaded generation 62 in the\napollo-central-systest-blobs bucket.\n\nThe hint-coverage fixtures gain StatelessHint(EnterScopeNewNode): the\nchanged class hashes reshape the Patricia tree, so the traversal now\nenters a new node where it previously did not. The experimental-libfuncs\nposeidon counts drop (66 -> 64, 57 -> 55) from compiler output changes\nin 2.19.5.\n\nCo-authored-by: Claude Opus 5 (1M context) <noreply@anthropic.com>\nCo-authored-by: Cursor <cursoragent@cursor.com>",
          "timestamp": "2026-09-22T08:26:51Z",
          "tree_id": "957c500b5c4628fa398a3b79df9f1a2fc44f7b27",
          "url": "https://github.com/starkware-libs/sequencer/commit/9cf4dd8589fe2eaac6326bb1b08c4f4d24b98837"
        },
        "date": 1790066821860,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 923.68959099,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1473.0961843,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "einat@starkware.co",
            "name": "einat-starkware",
            "username": "einat-starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "1860b9850b5c51858c50c0f5038933e49f932eef",
          "message": "workspace: bump workspace version to 0.20.0-rc.1 (#15147)",
          "timestamp": "2026-09-23T13:03:44Z",
          "tree_id": "a61a842d71a3cacdeee2c125bcdce0dd6c319592",
          "url": "https://github.com/starkware-libs/sequencer/commit/1860b9850b5c51858c50c0f5038933e49f932eef"
        },
        "date": 1790169816487,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 953.38821462,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1368.69877369,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "78365039+Yoni-Starkware@users.noreply.github.com",
            "name": "Yoni",
            "username": "Yoni-Starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "ceb15c1ccc9ac2089a382f290ce086b78d4707e7",
          "message": "apollo_batcher_config,apollo_config,starknet_api: add a storage access filter config (#15152)\n\nCo-authored-by: Claude Opus 5.5 (1M context) <noreply@anthropic.com>",
          "timestamp": "2026-09-24T12:45:59Z",
          "tree_id": "f45a89ab60cbc30043b726ca1e357fc4b04965f5",
          "url": "https://github.com/starkware-libs/sequencer/commit/ceb15c1ccc9ac2089a382f290ce086b78d4707e7"
        },
        "date": 1790255325309,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 903.44534629,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1377.64225877,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "78365039+Yoni-Starkware@users.noreply.github.com",
            "name": "Yoni",
            "username": "Yoni-Starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "ef75843e1452c43fcf03d3b38948960470af64b6",
          "message": "workspace: upgrade cairo compiler to v2.19.6 (#15155)\n\nAlso bumps cairo-native to 0.9.0-rc.8 and regenerates the fixtures affected\nby the new Sierra version (1.9.5), including cende blob generation 63.\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-09-30T08:41:25Z",
          "tree_id": "fbec92701285280397df4a2602b788f310d11166",
          "url": "https://github.com/starkware-libs/sequencer/commit/ef75843e1452c43fcf03d3b38948960470af64b6"
        },
        "date": 1790759235047,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 994.3857365700001,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1518.1315874000002,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "97383386+yoavGrs@users.noreply.github.com",
            "name": "yoavGrs",
            "username": "yoavGrs"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "d5a2f1efb1de019d72baddd1f6a743fb8f8a6d7a",
          "message": "apollo_storage,apollo_batcher,apollo_reverts: remove state commitment infos from storage (#15068)",
          "timestamp": "2026-10-11T07:39:06Z",
          "tree_id": "fd43e015faa544c6c3edcef71fbfd3efbc81434e",
          "url": "https://github.com/starkware-libs/sequencer/commit/d5a2f1efb1de019d72baddd1f6a743fb8f8a6d7a"
        },
        "date": 1791705490734,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 895.03431149,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1370.29221334,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "97383386+yoavGrs@users.noreply.github.com",
            "name": "yoavGrs",
            "username": "yoavGrs"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "6d801558e02bf97b35034a8f9dda100b8a2fadb3",
          "message": "apollo_storage: drop the legacy state commitment infos table and file at startup (#15075)\n\napollo_storage: remove the legacy state commitment infos file offset at startup",
          "timestamp": "2026-10-11T08:20:32Z",
          "tree_id": "b5c7fd426982ac4fc53b69d17762fc13b54e2b2b",
          "url": "https://github.com/starkware-libs/sequencer/commit/6d801558e02bf97b35034a8f9dda100b8a2fadb3"
        },
        "date": 1791708335545,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 773.16304948,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1181.58201813,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "matan.l@starkware.co",
            "name": "Matan Lior",
            "username": "matanl-starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "fb7deb338ce4c5a87ecce97a29803928e5e87881",
          "message": "starknet_api,apollo_l1_events: drop L1 handler messages whose payload exceeds a const limit (#15188)\n\nCo-authored-by: Claude Fable 5.1 <noreply@anthropic.com>",
          "timestamp": "2026-10-11T14:28:33Z",
          "tree_id": "ce9fade1680ab09c3ef1ecf68e68e625420eafa7",
          "url": "https://github.com/starkware-libs/sequencer/commit/fb7deb338ce4c5a87ecce97a29803928e5e87881"
        },
        "date": 1791729893443,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 884.18581762,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1322.67883155,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "matan.l@starkware.co",
            "name": "Matan Lior",
            "username": "matanl-starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "f27f295abdef5de9c805fbc680da729fe585e542",
          "message": "apollo_gateway_config,apollo_consensus_orchestrator_config: min gas price from versioned constants (#15200)\n\nThe L2 gas price floor lived in three copies that had to move together: the\nversioned constants `min_gas_price`, the `MIN_ALLOWED_GAS_PRICE` validator\nconstant and the default of the gateway stateless validator `min_gas_price`\nconfig. The validator constant is replaced by a runtime read of\n`VersionedConstants::latest_constants().min_gas_price`, which the orchestrator\nalready uses, and the gateway config default is derived from the same value.\nThe gateway field stays so each environment can still override the floor.\n\nCo-authored-by: Claude Fable 5.1 <noreply@anthropic.com>",
          "timestamp": "2026-10-12T08:42:47Z",
          "tree_id": "0b8283e70cb62085d084ee49a0547e2917486087",
          "url": "https://github.com/starkware-libs/sequencer/commit/f27f295abdef5de9c805fbc680da729fe585e542"
        },
        "date": 1791796464464,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 1132.8422402200001,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1613.98310188,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "97383386+yoavGrs@users.noreply.github.com",
            "name": "yoavGrs",
            "username": "yoavGrs"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "d0ac71d9a6a066925b7cc5cfe976cfb37d963ff0",
          "message": "starknet_api,apollo_storage,apollo_reverts: store per-block fee market info (#15175)\n\nCo-Authored-By: Claude Fable 5.1 <noreply@anthropic.com>",
          "timestamp": "2026-10-13T14:40:44Z",
          "tree_id": "6a7cde74055da7689b98844ecf23b1f7cf2804ba",
          "url": "https://github.com/starkware-libs/sequencer/commit/d0ac71d9a6a066925b7cc5cfe976cfb37d963ff0"
        },
        "date": 1791905175452,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 877.0430675900001,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1413.63477067,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "97383386+yoavGrs@users.noreply.github.com",
            "name": "yoavGrs",
            "username": "yoavGrs"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "71da8dd067adac5fae4932f274b0a1ca4347b5bc",
          "message": "starknet_patricia_storage: expose RocksDB ttl and a generic options string in the committer storage config (#15219)",
          "timestamp": "2026-10-14T14:56:58Z",
          "tree_id": "78d2a27c950e45e098c40c2b45ce644b25999e97",
          "url": "https://github.com/starkware-libs/sequencer/commit/71da8dd067adac5fae4932f274b0a1ca4347b5bc"
        },
        "date": 1791992350501,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 881.84761326,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1377.5514255399999,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "97383386+yoavGrs@users.noreply.github.com",
            "name": "yoavGrs",
            "username": "yoavGrs"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "26fecb789cdc0e749dfd002fca0a42cb1836fe7d",
          "message": "apollo_batcher,apollo_batcher_types: persist fee market info with the block and serve it (#15177)\n\nCo-authored-by: Claude Fable 5.1 <noreply@anthropic.com>",
          "timestamp": "2026-10-14T15:56:11Z",
          "tree_id": "542b7f1f26332a0acc6f54d853eef707d15bf676",
          "url": "https://github.com/starkware-libs/sequencer/commit/26fecb789cdc0e749dfd002fca0a42cb1836fe7d"
        },
        "date": 1791996223175,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 983.04733463,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1664.2473658800002,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "97383386+yoavGrs@users.noreply.github.com",
            "name": "yoavGrs",
            "username": "yoavGrs"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "c02ab257b85488da46440ab2ebbd363a5626682b",
          "message": "starknet_patricia_storage: add Storage::free_range, freeing whole files in RocksDB (#15224)",
          "timestamp": "2026-10-16T03:15:17Z",
          "tree_id": "8ea66425c9fffc203efebd4d2e5516acd56b79e9",
          "url": "https://github.com/starkware-libs/sequencer/commit/c02ab257b85488da46440ab2ebbd363a5626682b"
        },
        "date": 1792122579571,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 921.40967634,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1405.77475893,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "einat@starkware.co",
            "name": "einat-starkware",
            "username": "einat-starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "946dc234a85f38aa8414a2e7c90b58fd4508d7b4",
          "message": "workspace,starknet_transaction_prover: bump proving to sharp-8.0 and verify large proofs (#15228)\n\nPin privacy-prove and privacy-circuit-verify-v2 to the sharp-8.0 tip of\nstarkware-libs/proving (399cb4ea). The large prover now runs the privacy\nbootloader, so its output preimage carries the [num_tasks, output_size]\nprefix and converts into proof facts.\n\nThe small-proof circuit root changes, so V2 proofs from the previous\nprover no longer verify; provers are expected to upgrade. Regenerate the\nproof fixtures with the new prover.\n\nAdd a test that a large proof verifies from its proof facts.\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-10-18T07:20:01Z",
          "tree_id": "e45f180be510e9d1558386cedc59cda012e37614",
          "url": "https://github.com/starkware-libs/sequencer/commit/946dc234a85f38aa8414a2e7c90b58fd4508d7b4"
        },
        "date": 1792309307924,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 782.70604486,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1195.48765968,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "97383386+yoavGrs@users.noreply.github.com",
            "name": "yoavGrs",
            "username": "yoavGrs"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "0005ee99ddda890e9dd5a2722e988353df0112ae",
          "message": "starknet_committer,apollo_committer: range-delete commitment infos below the retention window (#15225)",
          "timestamp": "2026-10-19T10:43:03Z",
          "tree_id": "05d61fe86e55dd7816138d7a28a797b96222bdbf",
          "url": "https://github.com/starkware-libs/sequencer/commit/0005ee99ddda890e9dd5a2722e988353df0112ae"
        },
        "date": 1792408295033,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 803.7555429299999,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1239.93553064,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "97383386+yoavGrs@users.noreply.github.com",
            "name": "yoavGrs",
            "username": "yoavGrs"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "df9a8744dbe5ad5a3a973e59b0c503080ee1eb64",
          "message": "starknet_patricia_storage,apollo_committer: cache the commitment infos in a short-lived cache (#15233)",
          "timestamp": "2026-10-19T11:43:36Z",
          "tree_id": "4268f0ae4089ad42a43a2fa6441ffe73820b0181",
          "url": "https://github.com/starkware-libs/sequencer/commit/df9a8744dbe5ad5a3a973e59b0c503080ee1eb64"
        },
        "date": 1792411618450,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 878.06735612,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1272.28686816,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "97383386+yoavGrs@users.noreply.github.com",
            "name": "yoavGrs",
            "username": "yoavGrs"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "cddd141b03a75a396e3772fd1b8d9e82790a0100",
          "message": "apollo_committer,starknet_committer: drop the commitment infos lower bound (#15226)",
          "timestamp": "2026-10-19T12:28:19Z",
          "tree_id": "c380d09fbc023dc5c2de5f0581f1ab7014893d33",
          "url": "https://github.com/starkware-libs/sequencer/commit/cddd141b03a75a396e3772fd1b8d9e82790a0100"
        },
        "date": 1792413788786,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 815.62883818,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1226.79330165,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "78365039+Yoni-Starkware@users.noreply.github.com",
            "name": "Yoni",
            "username": "Yoni-Starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "3a10c1ac07ddef02eb1ba1a80acc09e2da6c3a37",
          "message": "workspace: upgrade cairo-native to v0.9.0-rc.9 (#15261)\n\nClaude-Session: https://claude.ai/code/session_01X6L1QTSz3DgKXZiiJUiHus\n\nCo-authored-by: Claude <noreply@anthropic.com>",
          "timestamp": "2026-10-28T08:11:34Z",
          "tree_id": "afed1bdd7dee7900a4a95f4015b98354e9a27c5c",
          "url": "https://github.com/starkware-libs/sequencer/commit/3a10c1ac07ddef02eb1ba1a80acc09e2da6c3a37"
        },
        "date": 1793177509473,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 828.79340199,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1353.83904491,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "matan.l@starkware.co",
            "name": "Matan Lior",
            "username": "matanl-starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "f6c2a797e1b4739b00dbfe0b83a02364f736f394",
          "message": "apollo_batcher: cancel the pre-confirmed writer when a proposal fails to build (#15262)\n\nA proposal that fails to build (aborted or errored) never becomes a block, yet the\nwriter flushed everything it had buffered once the block builder dropped the channel,\nso the feed could show transactions of a discarded proposal. The writer now carries a\ncancellation token, cancelled by the proposal task on any build error and by the\nbatcher as soon as it aborts the proposal; cancellation ends the writer without the\nfinal write. Successful proposals still flush on channel close.\n\nCo-authored-by: Claude Fable 5.1 <noreply@anthropic.com>",
          "timestamp": "2026-10-29T08:08:24Z",
          "tree_id": "d130162e1f9525f88fa2423f7e0c84cdba653b3d",
          "url": "https://github.com/starkware-libs/sequencer/commit/f6c2a797e1b4739b00dbfe0b83a02364f736f394"
        },
        "date": 1793262675401,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 1345.5341265,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 2129.70836826,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "avi.cohen@starkware.co",
            "name": "Avi Cohen",
            "username": "avi-starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "823e67acb6adb3a7f8e1bd1c1cec23aa9026a9a0",
          "message": "starknet_transaction_prover: backport the observability changes from main (#15288)\n\n* starknet_transaction_prover: expose Prometheus metrics with build identity (#14167)\n\n(cherry picked from commit 7d014c2402e2b25f1a4a19ebe3dce59ee7a394af)\n\n* starknet_transaction_prover: record proving outcomes and durations (#14168)\n\n(cherry picked from commit 8ff97f75f871b4291e109438fc54a211dc472552)\n\n* starknet_transaction_prover: HTTP request count, latency and in-flight metrics (#14169)\n\nAdds `HttpMetricsLayer` between the monitoring endpoints and the rest of the\nstack, so probes and scrapes don't distort the request-latency distribution. It\nrecords request count by bounded method/status labels, end-to-end latency with\nexplicit bucket bounds, and an in-flight gauge held by a shared `GaugeGuard`\nthat owns the increment as well as the decrement. The 2xx/4xx/5xx series are\npre-registered so a transport-failure alert reads zero instead of an absent\nseries. Tests install a per-test local recorder so their assertions are exact,\nand one pins the probe exclusion, which layer order alone had been enforcing.\n\nCo-authored-by: Claude Fable 5.1 <noreply@anthropic.com>\n(cherry picked from commit 29443db2564754e5397b9a5632fbf921597317f2)\n\n* starknet_transaction_prover: bump prover_panics_total on panic hook fire (#14170)\n\nBumps the new `prover_panics_total` counter from the panic hook before\nconstructing the backtrace, so dashboards can alert on panic rate without\nlog search. The pre-registered zero observation in `install_exporter`\nkeeps the series visible at scrape time even before the first panic.\n\nCo-authored-by: Claude Opus 4.7 (1M context) <noreply@anthropic.com>\n(cherry picked from commit bed3170fb11a331f3d5839df45de98f208feb642)\n\n* starknet_transaction_prover: track saturation and queue depth on the request path (#15027)\n\nAdds the state `/health` will read in the next PR: a `SaturationMonitor` that\nopens a window on the first busy-reject and closes it on any forward progress.\nReleasing a worker slot has to count, because once 503 pulls traffic away a\nclear that waited for a new request would latch 503 forever. The monitor also\ncounts held worker slots and reports saturation only while one is held, so a\nreject recorded after the last run released its slot cannot latch an idle pod.\nBoth reject arms go through `record_busy_reject`. Queue depth and queue-wait are\nalso exposed.\n\nCo-authored-by: Claude Opus 5 (1M context) <noreply@anthropic.com>\n(cherry picked from commit e3e4618aac9c459f881c7ce3ac214d7bf544d258)\n\n* starknet_transaction_prover: /health returns 503 when the service is saturated (#14171)\n\n`GET /health` now reports 503 once a busy-reject window has stayed open for\n`HEALTH_MAX_SATURATED_MS` (default 10s) with no worker slot acquired or\nreleased while proving work still holds a slot, so a load balancer can act on\nsustained overload instead of holding traffic on a pod that is only shedding\nit. It reads the saturation window from the previous PR, so recovery does not\ndepend on new traffic arriving, and an idle pod always reports 200.\n\nCo-authored-by: Claude Opus 5 (1M context) <noreply@anthropic.com>\n(cherry picked from commit ff0b1fb1d3f2c452c66fa1df52919a10dba6bfb9)\n\n* starknet_transaction_prover: log errors at origin and keep transaction data out of failure logs (#14172)\n\n(cherry picked from commit 6e30e3c3f952663b081cc7cc91dd836c9251d199)\n\n* starknet_transaction_prover: log resolved config at startup (secrets redacted) (#14684)\n\nReplaces the startup banner with one `config_resolved` info log that records\nthe build identity (version, git SHA) together with the resolved service and\nprover settings, which are the merge of the config file, environment\nvariables and CLI flags. The log includes `compiled_class_cache_size`,\n`prefetch_state` and `use_latest_versioned_constants` from the class-manager\nand executor sub-configs. The RPC and blocking-check URLs are logged\nhost-only. For TLS the line records only the transport, never the\ncertificate and key paths. Those paths still appear in the existing\nCLI-override lines when a flag or env var sets them.\n\nOne test feeds credential-bearing URLs and asserts the hosts are logged while\nthe password and API-key path segment are not. Another sets the three\nsub-config fields to non-default values and asserts the summary logs them.\n\nCo-authored-by: Claude Fable 5.1 <noreply@anthropic.com>\n(cherry picked from commit afae23763086d77956396492e523647c3693d014)\n\n* starknet_transaction_prover: only style text logs when stdout is a terminal (#15196)\n\n`fmt::layer()` enables ANSI styling whenever the default-on `ansi` feature is\ncompiled and `NO_COLOR` is unset. It does not check for a terminal. Under a\ncontainer scheduler stdout is a pipe, so every text line reaches the log\naggregator wrapped in escape sequences (`[2m`, `[0m`, `[32m INFO`).\n\nGate styling on `stdout().is_terminal()` and an unset or empty `NO_COLOR`,\nkeeping colour for local runs. `with_ansi` replaces the layer's own `NO_COLOR`\ncheck, so `text_log_ansi_enabled` applies both rules and is unit-tested. The\nJSON layer already forces ANSI off. The README now says when the text format\nis styled.\n\nCo-authored-by: Claude Opus 5 (1M context) <noreply@anthropic.com>\n(cherry picked from commit 9c0aea43b5e029801db71eed8fbeb3ce2fa32282)\n\n* starknet_transaction_prover: run blocking tasks inside the caller's tracing span (#15201)\n\nThreads in the tokio blocking pool start with no span entered. Logs emitted\nduring virtual block execution, class fetching and stwo proving therefore\nlost the fields of the enclosing spans, such as request_id and tx_hash.\n\nAdd spawn_blocking_in_current_span, which captures the current span before\nspawning and enters it on the blocking thread. Use it at the three blocking\ncall sites. A traced test checks that a log line from inside the blocking\ntask carries a field of the enclosing span.\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>\n(cherry picked from commit 4e8183bccb0caf0691067b1e06ab185822268aab)\n\n* starknet_transaction_prover: log JSON-RPC calls by bounded method name and batches by size (#15202)\n\nThe http_request line carries no method name, and a failed JSON-RPC call\nstill returns status 200, so the logs cannot tell calls apart. A jsonrpsee\nRPC middleware now logs one rpc_request line per single call with the\nmethod name, outcome, error code and latency, and one rpc_batch line per\nbatch with its size and latency, so a large batch cannot multiply the log\nvolume. The method name appears only when the server registers it, and no\nline carries params. Both transports install the middleware through\nprover_rpc_middleware.\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>\n(cherry picked from commit 312f7f6ca120d9db3ca775ed70166a09d4cc04b1)\n\n---------\n\nCo-authored-by: Claude Fable 5.1 <noreply@anthropic.com>",
          "timestamp": "2026-11-12T10:34:47Z",
          "tree_id": "73293bedc72debdf6efa91de12b0326282674067",
          "url": "https://github.com/starkware-libs/sequencer/commit/823e67acb6adb3a7f8e1bd1c1cec23aa9026a9a0"
        },
        "date": 1794480699695,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 833.82138574,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1408.9560659,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "141143145+AvivYossef-starkware@users.noreply.github.com",
            "name": "AvivYossef-starkware",
            "username": "AvivYossef-starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "91dd392c52fc33b135782a641d52ba0239f7bab6",
          "message": "workspace: upgrade cairo compiler to v2.22.0-rc.0 (#15317) (#15328)\n\n* workspace: upgrade cairo compiler to v2.22.0-rc.0 (#15317)\n\n* workspace: upgrade cairo compiler to v2.22.0-rc.0\n\nAlso bumps cairo-native to 0.9.0-rc.10 and moves proving to 7b3c99b\n(starkware-libs/proving#11 on sharp-8.0: only relaxes its cairo-lang requirement\nto 2.22.0-rc.0, so the prover and verifier are unchanged).\n\n- salsa is pinned to 0.28.2 in Cargo.lock, matching cairo's own lockfile:\n  cairo-lang-semantic 2.22.0-rc.0 does not compile against salsa 0.28.6.\n- The new Sierra version is 1.10.0. allowed_libfuncs.json mirrors cairo's\n  audited list: enum_match_v2 is allowed from 1.10, and enum_match,\n  enum_snapshot_match, enum_boxed_match, the *_const libfuncs and the old u96\n  guarantee checks are deprecated from 1.10.\n- The feature contracts import meta_tx_v0_syscall from corelib instead of\n  redeclaring it, since 2.22 rejects extern functions outside the corelib.\n- Regenerates the fixtures affected by the recompiled contracts.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* apollo_gateway_config: raise the default max_sierra_version to 1.10\n\nClasses compiled with cairo v2.22 are Sierra 1.10, which the default range\n(up to 1.9) rejected on declare.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* apollo_deployments: accept only Sierra 1.10 classes in the deployed gateways\n\nSierra 1.10 is produced by cairo v2.22, whose enum matches validate the variant\nindex before jumping on it. With min and max set to 1.10.0, new declares can't\ncontain the exploitable pattern.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n* workspace: pin proving to the merged cairo-lang bump\n\nstarkware-libs/proving-dev#692 merged into sharp-8.0 as 24d405e3 (mirrored to\nstarkware-libs/proving). Its Cargo files are identical to 7b3c99b; the merge\nonly adds CI workflow fixes.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>\n(cherry picked from commit 97eb8aa4f7b3e4e4d21f6a04772c21e6f202bbd8)\n\n* central_systest_blobs: regenerate blobs for cairo v2.22.0-rc.0\n\nThe recompiled account contract changes the operator address, and with it the\nfee token address, chain info and preconfirmed block. Uploads blob generation 65.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-25T12:50:12Z",
          "tree_id": "aa2a4d12404909479f0fe73f1c8a18cad222a266",
          "url": "https://github.com/starkware-libs/sequencer/commit/91dd392c52fc33b135782a641d52ba0239f7bab6"
        },
        "date": 1795612025058,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 998.46370787,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1444.02244401,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "78365039+Yoni-Starkware@users.noreply.github.com",
            "name": "Yoni",
            "username": "Yoni-Starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "268561126cf5c187bad19f2ed99f1292f0de9bed",
          "message": "apollo_compile_to_casm: add a sanity check on compiled classes (#15343)\n\n* apollo_compile_to_casm: add a sanity check on compiled classes\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01X6L1QSw7hMtLzSSGrX4NPY\n\n* apollo_compile_to_casm: sanity-check only the reachable code of compiled classes\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01X6L1QSw7hMtLzSSGrX4NPY\n\n* apollo_compile_to_casm: revert to the linear sanity check of compiled classes\n\nThis reverts commit 6813262e0.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01X6L1QSw7hMtLzSSGrX4NPY\n\n---------\n\nCo-authored-by: Claude <noreply@anthropic.com>",
          "timestamp": "2026-12-03T11:06:20Z",
          "tree_id": "4270ec7ec0b8f169e94afaf5bbd94c5a7ca21fd2",
          "url": "https://github.com/starkware-libs/sequencer/commit/268561126cf5c187bad19f2ed99f1292f0de9bed"
        },
        "date": 1796298044071,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 877.45851713,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1321.02140737,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "141143145+AvivYossef-starkware@users.noreply.github.com",
            "name": "AvivYossef-starkware",
            "username": "AvivYossef-starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "f78946affa2756c9d03107f95fadf5a4c685bc86",
          "message": "starknet_api,blockifier: stop formatting panic data past the trace length cap (#15364)\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-14T11:26:46Z",
          "tree_id": "fbc5406e8ae1592ca064410c75cd258e9f0c17a6",
          "url": "https://github.com/starkware-libs/sequencer/commit/f78946affa2756c9d03107f95fadf5a4c685bc86"
        },
        "date": 1797248736591,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 1062.59076749,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1481.67518544,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "146624637+leo-starkware@users.noreply.github.com",
            "name": "leo-starkware",
            "username": "leo-starkware"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "32ef92862a732185a42c63417cb82407b0a2bf87",
          "message": "workspace: bump VM, compiler, native. (#15361)\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-15T13:09:57Z",
          "tree_id": "3f6bcbeb3c65e89b7d44ff75a5a26dd3ff9305d2",
          "url": "https://github.com/starkware-libs/sequencer/commit/32ef92862a732185a42c63417cb82407b0a2bf87"
        },
        "date": 1797342073950,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 1007.02758857,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1522.15370274,
            "unit": "ms"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "97383386+yoavGrs@users.noreply.github.com",
            "name": "yoavGrs",
            "username": "yoavGrs"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "abb47816b03ad5ed35559499adb01e469c209ddc",
          "message": "papyrus_base_layer: log the host and endpoint index of the L1 node URLs (#15388)\n\nCo-authored-by: Claude Sonnet 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-17T09:03:43Z",
          "tree_id": "33a2250043623aa9a2ab397a8b4efad4f6419ad0",
          "url": "https://github.com/starkware-libs/sequencer/commit/abb47816b03ad5ed35559499adb01e469c209ddc"
        },
        "date": 1797499450873,
        "tool": "customSmallerIsBetter",
        "benches": [
          {
            "name": "full_committer_flow",
            "value": 934.78498353,
            "unit": "ms"
          },
          {
            "name": "tree_computation_flow",
            "value": 1468.7649506300002,
            "unit": "ms"
          }
        ]
      }
    ]
  }
}