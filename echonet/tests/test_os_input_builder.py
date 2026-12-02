import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "../.."))

from echonet.os_input_builder import OsInputBuildError, _old_block_number_and_hash

# Mainnet block 17396535's hash, as stored by block 17396545.
OLD_BLOCK_HASH = "0x327c1532c5cf4edeb59c2b7a8f983ec9c44db73e376052bef341227ff3e370e"


def _blob_with_storage_updates(storage_updates: dict) -> dict:
    return {"state_diff": {"storage_updates": {"L1": storage_updates}}}


class TestOldBlockNumberAndHash(unittest.TestCase):
    def test_reads_the_block_hash_contract_slot(self):
        blob = _blob_with_storage_updates(
            {
                "0x49d36570d4e46f48e99674bd3fcc84644ddd6b96f7c741b1562b82f9e004dc7": {
                    hex(17396535): "0x5"
                },
                "0x1": {"0x" + format(17396535, "064x"): OLD_BLOCK_HASH},
            }
        )

        result = _old_block_number_and_hash(blob, 17396545)

        self.assertEqual(result, [17396535, OLD_BLOCK_HASH])

    def test_returns_none_on_a_chain_younger_than_the_buffer(self):
        self.assertIsNone(_old_block_number_and_hash(_blob_with_storage_updates({}), 9))

    def test_reads_block_zero_at_the_buffer_boundary(self):
        blob = _blob_with_storage_updates({"0x1": {"0x0": OLD_BLOCK_HASH}})

        self.assertEqual(_old_block_number_and_hash(blob, 10), [0, OLD_BLOCK_HASH])

    def test_raises_when_the_slot_is_missing(self):
        blob = _blob_with_storage_updates({"0x1": {hex(17396534): OLD_BLOCK_HASH}})

        with self.assertRaises(OsInputBuildError):
            _old_block_number_and_hash(blob, 17396545)


if __name__ == "__main__":
    unittest.main()
