import pytest

from calc import add, divide


def numbers():
    return [1, 2, 3]


def test_add():
    assert add(2, 3) == 5


def test_docstring():
    """The docstring is part of the body."""
    assert add(-1, 1) == 0


def test_comment():
    # A comment in the body.
    total = 0
    for n in numbers():
        total = add(total, n)
    assert total == 6  # A comment after the code.


def test_one_line(): assert add(1, 1) == 2


@pytest.mark.parametrize("a, b, expected", [(1, 2, 3), (0, 0, 0)])
def test_parametrized(a, b, expected) -> None:
    assert add(a, b) == expected


class TestDivide:
    def test_divide(self):
        assert divide(6, 3) == 2

    @staticmethod
    def test_by_zero():
        with pytest.raises(ZeroDivisionError):
            divide(1, 0)

    def helper(self):
        return 1


class TestTabs:
	def test_tabs(self):
		assert add(1, 2) == 3
		# A trailing comment.

	def test_last(self):
		assert divide(1, 1) == 1
