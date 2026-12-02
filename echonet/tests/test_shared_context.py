import os
import sys
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "../.."))

from echonet import echonet_types

CONFIGURED_START_BLOCK = 17440000

# shared_context reads the config on import, and the config files only exist in the echonet pod.
echonet_types._CONFIG_CACHE = Mock()
echonet_types._CONFIG_CACHE.blocks.start_block = CONFIGURED_START_BLOCK

from echonet.l1_logic.l1_blocks import L1Blocks
from echonet.l1_logic.l1_manager import L1Manager
from echonet.shared_context import SharedContext, l1_manager, shared


class TestCommittedBlockNumber(unittest.TestCase):
    def setUp(self):
        self.shared = SharedContext()

    def test_defaults_to_the_block_before_the_configured_start_block(self):
        self.assertEqual(self.shared.get_committed_block_number(), CONFIGURED_START_BLOCK - 1)

    def test_is_the_block_before_the_start_block_until_the_first_blob(self):
        self.shared.set_current_start_block(17440841)

        self.assertEqual(self.shared.get_committed_block_number(), 17440840)

    def test_follows_the_last_blob(self):
        self.shared.set_current_start_block(17440841)
        self.shared.set_last_block(17440845)

        self.assertEqual(self.shared.get_committed_block_number(), 17440845)

    def test_exposes_an_l1_handler_of_the_start_block_before_its_blob(self):
        # After a resync to block N, the sequencer builds N before echonet sees any blob, so the
        # L1 block of an L1_HANDLER in N must already be exposed.
        start_block = 17440841
        l1_block_number = 26342228
        self.shared.set_current_start_block(start_block)
        l1_client = Mock()
        l1_client.get_block_by_number.return_value = {"result": {"number": hex(l1_block_number)}}
        l1_client.get_logs.return_value = {"result": [{"blockNumber": hex(l1_block_number)}]}
        l1_manager = L1Manager(
            l1_client=l1_client,
            get_last_proved_block_callback=lambda: (0, 0),
            get_last_echonet_block_callback=self.shared.get_committed_block_number,
        )

        with patch.object(L1Blocks, "find_l1_block_for_tx", return_value=l1_block_number):
            l1_manager.set_new_tx({"transaction_hash": "0xabc"}, 0, start_block)

        self.assertEqual(
            l1_manager.get_block_number()["result"],
            hex(l1_block_number + L1Manager.L1_SCRAPER_FINALITY_CONFIG_VALUE),
        )


class TestL1ManagerWiring(unittest.TestCase):
    def test_the_l1_manager_is_gated_on_the_committed_block_number(self):
        self.assertEqual(
            l1_manager.get_last_echonet_block_callback, shared.get_committed_block_number
        )


if __name__ == "__main__":
    unittest.main()
