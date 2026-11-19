# WishFinderSmithyNode

```c
typedef struct {
    uint32_t state;
    uint16_t category;
    uint16_t number;
    uint8_t reserved[2];
    uint16_t frame;
    uint8_t reserved_tail[4];
} WishFinderSmithyNode;
```

The Smithy row the player is on, filled by [`smithy_node`](../functions/smithy-node.md). It is 16
bytes, aligned to 4.

| Field | Description |
| --- | --- |
| `state` | The Smithy screen's whole state word (`uUIBlackSmith` +4). Its low bytes are `03 00` on the weapon and armor list. |
| `category` | The equipment type of the list (`uUIBlackSmith` +0x5c): a weapon type 7 to 21, or an armor type 1 to 5. See [Equipment types](../reference/equipment-types.md). |
| `number` | The number on the cursor's row, 0 for an empty row. |
| `reserved` | Always 0. The game holds no selected level on this list. |
| `frame` | Counts every fill of the list since WishFinder loaded. Two reads with the same `frame` saw the same fill. |
| `reserved_tail` | Always 0. |
