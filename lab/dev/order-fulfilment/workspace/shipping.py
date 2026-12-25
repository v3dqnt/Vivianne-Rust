BASE_CENTS = 500
PER_KG_CENTS = 100


def shipment_cost(grams):
    """Cents for one parcel: a base fee plus a charge per kilogram it weighs."""
    kilos = grams // 1000
    return BASE_CENTS + PER_KG_CENTS * kilos


def total_shipping(parcels):
    """Cents for a list of parcel weights in grams, one shipment each."""
    return sum(shipment_cost(grams) for grams in parcels)
