from shipping import shipment_cost


def quote_text(result):
    """Printable quote for a fulfilled order: one line per parcel, then the shipping total."""
    lines = [f"{w}: {grams} g, {shipment_cost(grams) / 100:.2f}" for w, grams in sorted(result["parcels"].items())]
    lines.append(f"shipping total {result['shipping_cents'] / 100:.2f}")
    return "\n".join(lines)


def parcel_count(result):
    """How many parcels the order goes out in."""
    return len(result["parcels"])


def heaviest(result):
    """Warehouse whose parcel weighs the most, or None for an empty order."""
    parcels = result["parcels"]
    return max(parcels, key=parcels.get) if parcels else None
