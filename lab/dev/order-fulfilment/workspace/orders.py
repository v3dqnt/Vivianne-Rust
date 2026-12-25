from shipping import total_shipping

GRAMS = {"mug": 400, "kettle": 1500, "tin": 250}


class Unfulfilled(Exception):
    """The stock on hand cannot cover an order line."""


def order_grams(order):
    """Total weight in grams of an order's (sku, qty) lines."""
    return sum(GRAMS[sku] * qty for sku, qty in order)


def fulfil(stock, order):
    """Reserve each (sku, qty) line of `order` and price one parcel per warehouse used.

    Returns {"parcels": {warehouse: grams}, "shipping_cents": cents}.
    """
    parcels = {}
    for sku, qty in order:
        plan = stock.allocate(sku, qty)
        if plan is None:
            raise Unfulfilled(f"not enough {sku}")
        for w, taken in plan:
            parcels[w] = parcels.get(w, 0) + taken * GRAMS[sku]
    return {"parcels": parcels, "shipping_cents": total_shipping(list(parcels.values()))}
