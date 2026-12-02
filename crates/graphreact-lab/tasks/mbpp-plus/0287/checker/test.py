class np:
    """What these tests use of numpy, where there is no numpy.

    The tests ask whether a value is an array, and whether two values
    are close. With no numpy no value is an array. Two numbers are close
    as numpy has it: when they are equal, or when neither is infinite
    and `|out - exp| <= atol + rtol * |exp|`. Two lists or tuples are
    close when they are as long as each other and close item by item.
    Nothing else is close. Where numpy would stretch one number over a
    list, or refuse a list whose rows differ in length, this does not.
    """

    ndarray = ()
    float64 = float32 = None

    @staticmethod
    def allclose(out, exp, rtol=1e-05, atol=1e-08):
        rows = (list, tuple)
        if isinstance(out, rows) and isinstance(exp, rows):
            return len(out) == len(exp) and all(
                np.allclose(one, other, rtol, atol) for one, other in zip(out, exp)
            )
        numbers = (bool, int, float, complex)
        if not (isinstance(out, numbers) and isinstance(exp, numbers)):
            return False
        if out == exp:
            return True
        infinite = float("inf")
        try:
            if abs(out) == infinite or abs(exp) == infinite:
                return False
            return abs(out - exp) <= atol + rtol * abs(exp)
        except OverflowError:
            return False
from math import inf

def is_floats(x) -> bool:
    # check if it is float; List[float]; Tuple[float]
    if isinstance(x, float):
        return True
    if isinstance(x, (list, tuple)):
        return all(isinstance(i, float) for i in x)
    if isinstance(x, np.ndarray):
        return x.dtype == np.float64 or x.dtype == np.float32
    return False


def assertion(out, exp, atol):
    if atol == 0 and is_floats(exp):
        atol = 1e-6
    if out != exp and atol != 0:
        assert np.allclose(out, exp, rtol=1e-07, atol=atol)
    else:
        assert out == exp, f"out: {out}, exp: {exp}"


inputs = [[2], [3], [4], [100], [0], [1], [1000000], [10], [10000], [90], [89], [1000002], [91], [1000001], [False], [True], [1000003], [92], [9], [17], [10001], [101], [93], [99], [8], [999999], [87], [102], [9999], [94], [103], [86], [98], [105], [88], [49], [85], [50], [1000004], [9998], [104], [1000005], [51], [10002], [5], [7], [106], [52], [84], [35], [97], [11], [72], [999998], [16], [12], [1000006], [96], [48], [47], [6], [13], [999997], [95], [36], [999996], [14], [15], [1000007], [9997], [37], [1000008], [18], [999995], [81], [46], [38], [19], [82], [107], [83], [39], [45], [53], [999994], [44], [54], [55], [108], [10003], [25], [10004], [71], [999993], [28], [73], [20], [40], [26], [27], [1000009], [56], [43], [10005], [9996], [109]]
results = [20.0, 56.0, 120.0, 1353400.0, 0.0, 4.0, 1.333335333334e+18, 1540.0, 1333533340000.0, 988260.0, 955860.0, 1.333343333358e+18, 1021384.0, 1.333339333342e+18, 0.0, 4.0, 1.333347333382e+18, 1055240.0, 1140.0, 7140.0, 1333933420004.0, 1394204.0, 1089836.0, 1313400.0, 816.0, 1.333331333334e+18, 893200.0, 1435820.0, 1333133340000.0, 1125180.0, 1478256.0, 862924.0, 1274196.0, 1565620.0, 924176.0, 161700.0, 833340.0, 171700.0, 1.333351333414e+18, 1332733419996.0, 1521520.0, 1.333355333454e+18, 182104.0, 1334333580020.0, 220.0, 560.0, 1610564.0, 192920.0, 804440.0, 59640.0, 1235780.0, 2024.0, 508080.0, 1.3333273333419999e+18, 5984.0, 2600.0, 1.3333593335020004e+18, 1198144.0, 152096.0, 142880.0, 364.0, 3276.0, 1.3333233333579999e+18, 1161280.0, 64824.0, 1.3333193333819999e+18, 4060.0, 4960.0, 1.3333633335580006e+18, 1332333579980.0, 70300.0, 1.333367333622001e+18, 8436.0, 1.3333153334139999e+18, 721764.0, 134044.0, 76076.0, 9880.0, 748660.0, 1656360.0, 776216.0, 82160.0, 125580.0, 204156.0, 1.3333113334539999e+18, 117480.0, 215820.0, 227920.0, 1703016.0, 1334733820056.0, 22100.0, 1335134140120.0, 487344.0, 1.3333073335019996e+18, 30856.0, 529396.0, 11480.0, 88560.0, 24804.0, 27720.0, 1.3333713336940012e+18, 240464.0, 109736.0, 1335534540220.0, 1331933819944.0, 1750540.0]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(square_Sum(*inp), exp, 0)
